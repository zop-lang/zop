# Tree-sitter for Zop

This grammar targets the bootstrap language. The editor uses it for syntax
highlighting while the compiler owns diagnostics and name resolution.
The scanner tracks up to 256 nested indentation levels. It leaves comments
in the tree and ignores blank lines when measuring indentation.

Run from this directory with Node.js, the Tree-sitter CLI and a C compiler.

```sh
tree-sitter generate
tree-sitter parse -p . -q -s ../../bootstrap/*.zop ../../examples/*.zop ../../benchmarks/javascript/*.zop
tree-sitter highlight -p . ../../examples/records.zop
```

The [Neovim build](../neovim) packages the native parser and shared
highlight queries. Generated parser files stay local.
