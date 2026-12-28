module.exports = grammar({
  name: "functions",
  rules: {
    functions: $ => seq("functions", $.identifier, repeat(seq(",", $.identifier)), optional("with charts")),
    identifier: _ => /[a-zA-Z_][a-zA-Z_0-9]*/,
  },
});
