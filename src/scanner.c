// Cover grammar shared by all paragraph lists. The enclosing parser owns
// delimiters. mark_end lets us inspect indentation without consuming a closer.
#include "tree_sitter/parser.h"
#include <stdlib.h>
#include <string.h>

typedef struct { uint32_t baseline; } State;
void *tree_sitter_bloom_example_external_scanner_create(void) { return calloc(1, sizeof(State)); }
void tree_sitter_bloom_example_external_scanner_destroy(void *p) { free(p); }
unsigned tree_sitter_bloom_example_external_scanner_serialize(void *p, char *buf) {
    memcpy(buf, p, sizeof(State));
    return sizeof(State);
}
void tree_sitter_bloom_example_external_scanner_deserialize(void *p, const char *buf, unsigned len) {
    if (len == sizeof(State)) memcpy(p, buf, len);
    else memset(p, 0, sizeof(State));
}
static void take(TSLexer *l) { l->advance(l, false); }
static bool eat(TSLexer *l, int c) {
    if (l->lookahead != c) return false;
    take(l);
    return true;
}
static bool space(int c) { return c == ' ' || c == '\t' || c == '\r'; }
static void line(TSLexer *l) {
    while (!l->eof(l) && l->lookahead != '\n') take(l);
}
static unsigned run(TSLexer *l, int c) {
    unsigned n = 0;
    while (eat(l, c)) ++n;
    return n;
}
static bool quoted(TSLexer *l, int c) {
    unsigned n = run(l,c);
    if (c == '"' && n == 2) return true;
    if (c == 39 && n == 1) {
        // A lifetime has no closing apostrophe.
        if (l->eof(l) || l->lookahead == '\n') return true;
        eat(l, '\\');
        if (!l->eof(l)) take(l);
        eat(l,39);
        return true;
    }
    while (!l->eof(l)) {
        if (n == 1 && c == '"' && eat(l,'\\')) {
            if (!l->eof(l)) take(l);
        } else if (l->lookahead == c) {
            if (n == 1) { take(l); return true; }
            if (run(l,c) == n) return true;
        } else take(l);
    }
    return false;
}
// A bare ::: shields unbalanced content. Qualified directives use the same
// closing line, but keep the opening selector for the recursive parser.
static bool fence(TSLexer *l) {
    line(l);
    while (eat(l,'\n')) {
        while (space(l->lookahead)) take(l);
        if (run(l,':') == 3) {
            while (space(l->lookahead)) take(l);
            if (eat(l,'/') && eat(l,'/')) line(l);
            if (l->eof(l) || l->lookahead == '\n') return true;
        }
        line(l);
    }
    return false;
}

enum { FIRST, NEXT, STANDALONE };
bool tree_sitter_bloom_example_external_scanner_scan(void *p, TSLexer *l, const bool *valid) {
    if (valid[FIRST] && valid[NEXT]) return false; // recovery
    State *state = p;
    bool initial = valid[FIRST] || valid[STANDALONE];
    if (!initial && !valid[NEXT]) return false;
    bool newline = valid[STANDALONE];
    bool doc = false;
    unsigned col;
    for (;;) {
        while (space(l->lookahead) || l->lookahead == '\n') {
            newline |= l->lookahead == '\n';
            l->advance(l, true);
        }
        col = l->get_column(l);
        if (!eat(l,'/')) break;
        if (!eat(l,'/')) return false;
        if (l->lookahead == '/') { doc = true; break; }
        line(l);
    }
    if (!newline || l->eof(l)) return false;
    unsigned baseline = initial ? col : state->baseline;
    if (col < baseline) return false;
    l->result_symbol = valid[STANDALONE] ? STANDALONE : initial ? FIRST : NEXT;
    char stack[512];
    unsigned depth = 0;
    bool content = false, first_on_line = true;
    if (doc) { line(l); content = true; l->mark_end(l); }
    while (!l->eof(l)) {
        int c = l->lookahead;
        if (space(c)) { take(l); continue; }
        if (c == '\n') {
            unsigned lines = 0;
            do {
                take(l);
                ++lines;
                while (space(l->lookahead)) take(l);
            } while (l->lookahead == '\n');
            first_on_line = true;
            unsigned indent = l->get_column(l);
            if (!depth && (indent < baseline || (lines > 1 && indent == baseline))) break;
            continue;
        }
        if (c == ')' || c == ']' || c == '}') {
            if (!depth) break;
            if (stack[--depth] != c) return false;
            take(l);
        } else if (c == '(' || c == '[' || c == '{') {
            if (depth == sizeof stack) return false;
            stack[depth++] = c == '(' ? ')' : c == '[' ? ']' : '}';
            take(l);
        } else if (c == '"' || c == 39 || c == 96) {
            if (!quoted(l,c)) return false;
        } else if (first_on_line && c == ':') {
            if (run(l,':') == 3 && !fence(l)) return false;
        } else if (eat(l,'/')) {
            if (eat(l,'/')) {
                line(l);
                // Keep a trailing comment outside the selected grammar's
                // input. Later content in this group will extend the token.
                if (!depth) continue;
            }
        } else if (eat(l,'r')) {
            unsigned hashes = run(l,'#');
            if (eat(l,'"')) {
                for (;;) {
                    if (l->eof(l)) return false;
                    if (eat(l,'"')) { if (run(l,'#') >= hashes) break; }
                    else take(l);
                }
            }
        } else take(l);
        first_on_line = false;
        content = true;
        l->mark_end(l);
    }
    if (!content || depth) return false;
    state->baseline = baseline;
    return true;
}
