#pragma once
/* A call's name under its picture in the GamePad's call picker: a 128-texel
 * cell, whole names only. Up to ten letters are drawn at twice the 5x7 font's
 * size; a longer name keeps its height and is narrowed to the cell. No GX2
 * dependencies (call_picker.h draws it). */
#include <stdint.h>

/* The longest label kept, with its terminator. */
#define CALL_LABEL_CAPACITY 32

/* The label's width in texels, and where it starts in the cell: inside the
 * cell's two-texel frame. */
static inline int call_label_width(int len) { return len * 12 > 124 ? 124 : len * 12; }
static inline int call_label_left(int len) { return len * 12 > 120 ? 2 : 8; }

/* How much (0..255) of texel column `dx` of a `len`-letter label is ink in one
 * row of the font: `rows[i]` is that row of letter i, bit 4 its left column.
 * Each letter is six font columns (the last one the gap). */
static inline int call_label_ink(const uint8_t *rows, int len, int dx) {
    /* Units in which a texel is `texel` long and a font column `column`. */
    int texel = 6 * len, column = call_label_width(len);
    int from = dx * texel, to = from + texel, ink = 0;
    for (int i = from / column; i * column < to && i < 6 * len; ++i) {
        if (i % 6 == 5 || !(rows[i / 6] & (1 << (4 - i % 6)))) continue;
        int lo = i * column > from ? i * column : from;
        int hi = (i + 1) * column < to ? (i + 1) * column : to;
        ink += hi - lo;
    }
    return ink * 255 / texel;
}
