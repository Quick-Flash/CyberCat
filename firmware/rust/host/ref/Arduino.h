// Host stand-in for the Arduino core, enough for pet.cpp, ui.cpp and art.cpp.
#pragma once
#include <stdint.h>
#include <stddef.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <time.h>
#include <algorithm>
#include <cmath>
#include <utility>

using std::abs;
using std::max;
using std::min;

#define PI 3.1415926535897932384626433832795
#define constrain(amt, low, high) ((amt) < (low) ? (low) : ((amt) > (high) ? (high) : (amt)))
#define HIGH 1
#define LOW 0
#define OUTPUT 1
#define INPUT_PULLUP 2

uint32_t millis();
void delay(uint32_t ms);
long random(long howbig);
long random(long howsmall, long howbig);
inline void randomSeed(unsigned long) {}
inline void pinMode(int, int) {}
inline void digitalWrite(int, int) {}

time_t host_time(time_t* out);
#define time(x) host_time(x)

struct HostSerial {
  void println(const char* text = "") { if (verbose) ::printf("%s\n", text); }
  void printf(const char* format, ...) {
    if (!verbose) return;
    va_list args;
    va_start(args, format);
    ::vprintf(format, args);
    va_end(args);
  }
  bool verbose = false;
};
extern HostSerial Serial;

struct HostRestart {};
struct HostEsp {
  [[noreturn]] void restart() { throw HostRestart{}; }
};
extern HostEsp ESP;

// FreeRTOS pieces pet.cpp uses for its saver task. The task body runs inline on each
// notification and leaves its loop through an exception when no notification is pending.
typedef void* SemaphoreHandle_t;
typedef void* TaskHandle_t;
typedef void (*TaskFunction_t)(void*);
#define pdTRUE 1
#define portMAX_DELAY 0xffffffffu
inline SemaphoreHandle_t xSemaphoreCreateMutex() { return (void*)1; }
inline int xSemaphoreTake(SemaphoreHandle_t, uint32_t) { return 1; }
inline int xSemaphoreGive(SemaphoreHandle_t) { return 1; }
int xTaskCreatePinnedToCore(TaskFunction_t task, const char*, uint32_t, void*, int, TaskHandle_t* handle, int);
uint32_t ulTaskNotifyTake(int, uint32_t);
void xTaskNotifyGive(TaskHandle_t task);
