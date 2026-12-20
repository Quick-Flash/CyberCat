#pragma once
#include <stdlib.h>
#define MALLOC_CAP_DMA 0
inline void* heap_caps_malloc(size_t size, int) { return malloc(size); }
