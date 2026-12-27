#pragma once
#include <Arduino.h>
#if CONFIG_IDF_TARGET_ESP32S3
constexpr char FAMILY[] = "ESP32-S3";
inline bool allowedPin(int n) { return n >= 4 && n <= 18; }
#elif CONFIG_IDF_TARGET_ESP32
constexpr char FAMILY[] = "ESP32";
inline bool allowedPin(int n) {
  return n == 21 || n == 22 || n == 25 || n == 26 || n == 27 || n == 32 ||
         n == 33;
}
#else
#error Unsupported agent target
#endif
constexpr char VERSION[] = "0.6.0";
constexpr uint8_t ADDRESSES[] = {0x3c, 0x3d, 0x68, 0x69};
constexpr char CAPS[] = "[\"system_info\",\"memory_info\",\"i2c_scan\","
                        "\"sensor_test\",\"ping\",\"capabilities\"]";
constexpr char EXTENDED_CAPS[] =
    "[\"system_info\",\"memory_info\",\"i2c_scan\",\"sensor_test\",\"ping\","
    "\"capabilities\",\"gpio_input\",\"i2c_clock\"]";
