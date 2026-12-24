/* A call's name in the GamePad's call picker: whole, inside its cell, and at
 * the usual size while it fits there. */
#include <assert.h>
#include <string.h>
#include "../call_label.h"

/* Every letter a solid bar across its five font columns. */
static void draw(const char *name) {
    int len = (int)strlen(name), width = call_label_width(len);
    uint8_t rows[CALL_LABEL_CAPACITY];
    memset(rows, 31, sizeof(rows));
    assert(call_label_left(len) >= 2 && call_label_left(len) + width <= 128);
    /* Long names end inside the frame's right side. */
    if (len > 10) assert(call_label_left(len) + width <= 126);
    int ink = 0;
    for (int dx = 0; dx < width; ++dx) {
        int a = call_label_ink(rows, len, dx);
        assert(a >= 0 && a <= 255);
        ink += a;
        /* Up to ten letters: two texels a font column, nothing blurred. */
        if (len <= 10) assert(a == (dx / 2 % 6 == 5 ? 0 : 255));
    }
    /* Five of every six columns are ink: no letter is cut off. */
    int want = width * 5 / 6 * 255;
    assert(ink > want - 2 * width && ink <= want + 255);
}

int main(void) {
    draw("DODO");
    draw("STEGOSAUR.");
    draw("STEGOSAURUS");
    draw("ANKYLOSAURUS");
    draw("PARASAUROLOPHUS");
    draw("CARCHARODONTOSAURUS");
    draw("ABCDEFGHIJKLMNOPQRSTUVWXYZABCDE");
    return 0;
}
