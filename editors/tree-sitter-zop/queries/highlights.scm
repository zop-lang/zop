; Copyright (c) 2026 Windsor Nguyen.
; SPDX-License-Identifier: Apache-2.0

(comment) @comment
(documentation) @comment.documentation
(string) @string
(integer) @number
(float) @number.float
(boolean) @boolean

["from" "import"] @keyword.import
["fn" "kn"] @keyword.function
["type" "case" "distinct"] @keyword.type
["mut" "give"] @keyword.modifier
["if" "else"] @keyword.conditional
["loop" "step" "break" "continue" "for" "in" "while"] @keyword.repeat
["fail" "fails" "with" "try" "to" "catch"] @keyword.exception
"return" @keyword.return
["and" "or" "not"] @keyword.operator

[".." "+" "-" "*" "/" "//" "%" "@" "=" "==" "!=" "<" ">" "<=" ">=" "->"] @operator
["." "," ":"] @punctuation.delimiter
["(" ")" "[" "]"] @punctuation.bracket

(identifier) @variable
(import_declaration module: (identifier) @module)
(import_declaration name: (identifier) @function)
(function_declaration name: (identifier) @function)
(parameter name: (identifier) @variable.parameter)
(type_declaration name: (identifier) @type)
(type name: (identifier) @type)
(case name: (identifier) @constant)
(field name: (identifier) @variable.member)
(member_expression name: (identifier) @variable.member)
(call function: (identifier) @function.call)
(light_call function: (identifier) @function.call)
(argument label: (identifier) @variable.parameter)
