/**
 * A tree-sitter grammar for chain text 1 and 2, the text form of the
 * graph of one part. The reference is crates/chain-syntax, which parses
 * the same language.
 *
 * Each line is one node of the tree. The indent is not in the tree,
 * because it only says which line holds which. An editor needs the
 * kinds of token on a line, and the crate checks the nesting.
 */

const WORD = /[\p{L}_][\p{L}\p{N}_.:\/+\-]*/;
const QUOTED = /"([^"\\\n]|\\.)*"/;
const NUMBER = /[+-]?[0-9]+(\.[0-9]+)?(dB|Hz|kHz|ms|s|%|st)?/;

module.exports = grammar({
  name: "chain",

  extras: ($) => [/[ \t]/, $.comment],

  word: ($) => $.word,

  conflicts: ($) => [
    [$.kind, $._value],
    [$.kind, $.lane],
  ],

  rules: {
    source_file: ($) =>
      seq(repeat($._eol), $.header, repeat(seq($._eol, optional($._item)))),

    _eol: () => /\r?\n/,

    comment: () => token(seq("--", /[^\n]*/)),

    header: ($) => seq("chain", $.version, optional($.name), repeat($.field)),

    version: () => /[0-9]+/,

    _item: ($) =>
      choice($.graph_node, $.wire, $.branch, $.mods, $.checks, $.node, $.check),

    graph_node: ($) =>
      seq($.role, optional(alias($.word, $.kind)), optional($.id), optional($.name), repeat($.field)),

    role: () => choice("strip", "bus", "master", "send", "vca", "producer", "io"),

    node: ($) =>
      seq(
        $.kind,
        optional($.id),
        optional($.name),
        optional($.linked),
        repeat($.field),
        optional($.keeps),
        optional($.modulation),
      ),

    linked: ($) => seq("link", $.definition),

    definition: ($) => choice($.word, $.quoted),

    keeps: ($) => seq("keeps", $.key, repeat(seq(",", $.key))),

    modulation: ($) => seq("->", $.link, repeat(seq(",", $.link))),

    link: ($) => seq($.target, $._value),

    target: ($) => seq($.id, token.immediate("."), $.key),

    branch: ($) =>
      seq(
        "|",
        optional($.branch_name),
        optional($.id),
        repeat($.field),
        optional($.keeps),
      ),

    mods: () => "mods",

    checks: () => "checks",

    check: ($) =>
      seq(
        repeat1($._value),
        $.compare,
        $._value,
        optional(seq("+-", $._value)),
      ),

    compare: () => choice("<=", ">=", "<", ">", "="),

    wire: ($) => seq($.end, $.arrow, $.end),

    arrow: () => choice("->", "=>"),

    end: ($) =>
      choice(
        seq($.id, optional(seq(token.immediate("."), $.port))),
        $.lane,
        $.outside,
      ),

    port: ($) => choice($.word, $.quoted),

    lane: ($) => $.quoted,

    outside: () => token(seq("@", QUOTED)),

    branch_name: ($) => choice($.word, $.quoted),

    kind: ($) => choice($.word, $.quoted),

    name: ($) => $.quoted,

    key: ($) => choice($.word, $.quoted),

    field: ($) => seq($.field_key, $._value, repeat(seq(",", $._value))),

    field_key: () => token(seq(choice(WORD, QUOTED), "=")),

    _value: ($) => choice($.note, $.number, $.word, $.quoted, $.reference),

    reference: ($) => choice($.outside, $.node_reference),

    node_reference: () => /@[\p{L}\p{N}_\-]+/,

    id: () => /#[\p{L}\p{N}_\-]+/,

    note: () => /[0-9]+\/[0-9]+[.t]?/,

    number: () => token(prec(-1, NUMBER)),

    word: () => WORD,

    quoted: () => QUOTED,
  },
});
