#include <stdint.h>

uint32_t bump(uint32_t x) {
    return x + UINT32_C(1);
}

int32_t mirror(int32_t x) {
    return x;
}
