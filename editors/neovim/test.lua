-- Copyright (c) 2026 Windsor Nguyen.
-- SPDX-License-Identifier: Apache-2.0

-- Run from the repository root with the built plugin on 'runtimepath'.
local function check(client)
  assert(vim.bo.filetype == "zop")
  assert(vim.bo.commentstring == "# %s")

  for _, path in ipairs(vim.fn.globpath("bootstrap,examples,benchmarks/javascript", "*.zop", false, true)) do
    local text = table.concat(vim.fn.readfile(path, "b"), "\n")
    local root = vim.treesitter.get_string_parser(text, "zop"):parse()[1]:root()
    assert(not root:has_error(), path)
    if path == "examples/fibonacci.zop" then
      -- Both recursive calls must be operands of +, even though light calls take full expressions.
      local body = root:named_child(0):field("body")[1]
      local sum = body:named_child(body:named_child_count() - 1)
      assert(sum:type() == "binary_expression")
      assert(sum:named_child(0):type() == "call" and sum:named_child(1):type() == "call")
    end
  end

  local function highlighted(row, col, name)
    for _, capture in ipairs(vim.treesitter.get_captures_at_pos(0, row, col)) do
      if capture.capture == name then return end
    end
    error("missing @" .. name)
  end

  highlighted(0, 3, "function")
  highlighted(0, 7, "variable.parameter")
  highlighted(0, 13, "type")
  highlighted(4, 4, "function.call")
  local reply = assert(client:request_sync("textDocument/definition", {
    textDocument = vim.lsp.util.make_text_document_params(0),
    position = { line = 4, character = 4 },
  }, 3000, 0))
  assert(vim.deep_equal(reply.result.range.start, { line = 0, character = 3 }))

  -- Exercise incremental recovery without writing the example back to disk.
  local parser = vim.treesitter.get_parser()
  vim.api.nvim_buf_set_lines(0, 1, 2, false, { '    write "unfinished # string' })
  assert(parser:parse()[1]:root():has_error())
  highlighted(1, 24, "string")
  highlighted(3, 3, "function")
  vim.api.nvim_buf_set_lines(0, 1, 2, false, { "    left + right" })
  vim.api.nvim_buf_set_lines(0, 4, 5, false, { "    add(" })
  assert(parser:parse()[1]:root():has_error())
  vim.api.nvim_buf_set_lines(0, 4, 5, false, { "    ## Add both numbers", "    add 20, 22" })
  assert(not parser:parse()[1]:root():has_error())
  highlighted(4, 4, "comment.documentation")
  highlighted(5, 4, "function.call")
end

vim.api.nvim_create_autocmd("LspAttach", {
  once = true,
  callback = function(event)
    local ok, err = pcall(check, vim.lsp.get_client_by_id(event.data.client_id))
    if not ok then
      print(err)
      vim.cmd("cquit")
    end
    print("Zop highlighting, definition and edit recovery passed")
    vim.cmd("qa!")
  end,
})
vim.defer_fn(function()
  print("zop-lsp failed to attach")
  vim.cmd("cquit")
end, 5000)
vim.cmd.edit("examples/answer.zop")
