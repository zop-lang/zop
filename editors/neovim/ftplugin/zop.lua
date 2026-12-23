-- Copyright (c) 2026 Windsor Nguyen.
-- SPDX-License-Identifier: Apache-2.0

vim.bo.commentstring = "# %s"
vim.bo.expandtab = true
vim.bo.shiftwidth = 4
vim.b.undo_ftplugin = "setlocal commentstring< expandtab< shiftwidth< | lua vim.treesitter.stop()"
vim.treesitter.start()
