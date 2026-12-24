// Copyright (c) 2026 Windsor Nguyen.
// SPDX-License-Identifier: Apache-2.0

const list = item => seq(item, repeat(seq(',', item)), optional(','));

module.exports = grammar({
  name: 'zop',

  word: $ => $.identifier,
  extras: $ => [/\s/, $.comment, $.documentation],
  externals: $ => [$._newline, $._indent, $._dedent, $._error_recovery],

  rules: {
    source_file: $ => seq(repeat($.import_declaration), repeat(choice($.function_declaration, $.type_declaration))),
    import_declaration: $ => seq('from', field('module', $.identifier),
      optional(seq('.', field('module', $.identifier))), 'import',
      field('name', $.identifier), repeat(seq(',', field('name', $.identifier))), $._newline),

    type_declaration: $ => seq('type', field('name', $.identifier), choice(
      seq(choice('distinct', '='), $.type, $._newline),
      seq($._indent, repeat1(seq(choice($.field, $.case), $._newline)), $._dedent),
    )),
    field: $ => seq(field('name', $.identifier), ':', $.type),
    case: $ => seq('case', field('name', $.identifier), optional($.parameters)),

    function_declaration: $ => seq(
      choice('fn', 'kn'), field('name', $.identifier),
      optional(choice($.parameters, seq('(', optional($.parameters), ')'))),
      optional(seq('->', field('result', $.type))),
      optional(seq('or', 'fails', optional(seq('with', $.type)))),
      field('body', $.block),
    ),
    parameters: $ => list($.parameter),
    parameter: $ => seq(optional(choice('mut', 'give')), field('name', $.identifier), ':', $.type),
    type: $ => seq(field('name', $.identifier),
      optional(seq('[', optional(list(choice($.identifier, $.integer))), ']'))),

    block: $ => seq($._indent, repeat1($._statement), $._dedent),
    _statement: $ => choice(
      $.if_expression,
      $.while_expression,
      $.for_expression,
      $.loop_expression,
      seq(choice('break', 'continue'), $._newline),
      seq(choice($.return_statement, $.fail_statement, $.assignment, $._expression),
        choice($._newline, repeat1($.catch_clause))),
    ),
    if_expression: $ => seq('if', $._expression, $.block, optional(seq('else', $.block))),
    while_expression: $ => seq('while', $._expression, $.block),
    loop_expression: $ => seq(
      'loop', optional(seq(field('index', $.identifier), '=')),
      field('start', $._expression), '..', field('stop', $._expression),
      optional(seq('step', field('stride', $._expression))), field('body', $.block),
    ),
    for_expression: $ => seq('for', $.identifier, 'in', $._expression, $.block),
    return_statement: $ => seq('return', optional($._expression)),
    fail_statement: $ => seq('fail', 'with', $._expression),
    catch_clause: $ => seq('catch', repeat1($.identifier), $.block),
    assignment: $ => seq(choice($.identifier, $.member_expression),
      optional(seq(':', $.type)), '=', $._expression),

    _expression: $ => choice(
      prec(1, $._primary), $.light_call, $.unary_expression, $.binary_expression,
      $.try_expression,
    ),
    _primary: $ => choice(
      $.identifier, $.integer, $.float, $.string, $.boolean,
      $.member_expression, $.call, $.index_expression, seq('(', $._expression, ')'),
    ),
    member_expression: $ => prec(9, seq($._primary, '.', field('name', $.identifier))),
    index_expression: $ => prec(9, seq($._primary, '[', list($._expression), ']')),
    call: $ => prec(9, seq(field('function', $._primary), '(', optional(list($.argument)), ')')),
    // Parentheses bind first. A light call consumes entire comma-separated expressions.
    light_call: $ => prec.right(0, seq(field('function', $._primary), list($.argument))),
    argument: $ => prec(1, seq(optional(seq(field('label', $.identifier), '=')), $._expression)),
    try_expression: $ => prec.right(0, seq('try', 'to', $._expression)),
    unary_expression: $ => prec(8, seq(choice('+', '-', 'not'), $._expression)),
    binary_expression: $ => choice(...[
      'or', 'and', choice('==', '!=', '<', '<=', '>', '>='),
      choice('+', '-'), '@', choice('*', '/', '//', '%'),
    ].map((operator, index) => prec.left(index + 2,
      seq($._expression, operator, $._expression)))),

    identifier: _ => /[A-Za-z_][A-Za-z0-9_]*/,
    integer: _ => /[0-9]+/,
    float: _ => /[0-9]+\.[0-9]+([eE][+-]?[0-9]+)?/,
    boolean: _ => choice('true', 'false'),
    string: _ => seq(/"([^"\\\r\n]|\\.)*/, token.immediate('"')),
    comment: _ => /#[^\r\n]*/,
    documentation: _ => token(prec(1, /##[^\r\n]*/)),
  },
});
