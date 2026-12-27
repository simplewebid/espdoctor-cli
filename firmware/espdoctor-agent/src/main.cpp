// Local UART agent. No boot-time I2C, radio startup, storage access or actuator
// commands.
#include "policy.h"
#include <Wire.h>
#include <cJSON.h>
#include <esp_heap_caps.h>
#include <esp_system.h>
#include <esp_timer.h>
#include <math.h>
#include <memory>
namespace {
char line[385];
size_t used = 0;
bool discard = false, greeted = false;
uint32_t lastBeacon = 0, lastRequest = 0;
const cJSON *field(const cJSON *j, const char *k) {
  return cJSON_GetObjectItemCaseSensitive(j, k);
}
bool keys(const cJSON *j, std::initializer_list<const char *> names) {
  if (!cJSON_IsObject(j) || cJSON_GetArraySize(j) != int(names.size()))
    return false;
  for (auto k : names)
    if (!field(j, k))
      return false;
  return true;
}
bool number(const cJSON *j, unsigned max, unsigned &out) {
  if (!cJSON_IsNumber(j) || !(j->valuedouble >= 0 && j->valuedouble <= max) ||
      floor(j->valuedouble) != j->valuedouble)
    return false;
  out = unsigned(j->valuedouble);
  return true;
}
bool is(const cJSON *j, const char *s) {
  return cJSON_IsString(j) && strcmp(j->valuestring, s) == 0;
}
void error(unsigned id, const char *code) {
  Serial.printf("{\"protocol\":1,\"request_id\":%u,\"status\":\"error\","
                "\"error\":{\"code\":\"%s\"}}\n",
                id, code);
}
void ok(unsigned id, const char *body) {
  Serial.printf(
      "{\"protocol\":1,\"request_id\":%u,\"status\":\"ok\",\"result\":%s}\n",
      id, body);
}
struct ReleaseBus {
  ~ReleaseBus() { Wire.end(); }
};
void peripheral(unsigned id, const cJSON *p, bool test) {
  unsigned sda, scl, address = 0;
  bool oled = false;
  unsigned hz = 100000;
  bool clock = field(p, "hz") != nullptr;
  if ((clock && (!number(field(p, "hz"), 400000, hz) ||
                 (hz != 100000 && hz != 400000))) ||
      !(test ? (clock ? keys(p, {"sda", "scl", "sensor", "address", "hz"})
                      : keys(p, {"sda", "scl", "sensor", "address"}))
             : (clock ? keys(p, {"sda", "scl", "hz"})
                      : keys(p, {"sda", "scl"}))) ||
      !number(field(p, "sda"), 48, sda) || !number(field(p, "scl"), 48, scl) ||
      sda == scl || !allowedPin(sda) || !allowedPin(scl)) {
    error(id, "invalid_params");
    return;
  }
  if (test) {
    oled = is(field(p, "sensor"), "ssd1306");
    if (!number(field(p, "address"), 127, address) ||
        !(oled ? (address == 0x3c || address == 0x3d)
               : (is(field(p, "sensor"), "mpu6050") &&
                  (address == 0x68 || address == 0x69)))) {
      error(id, "invalid_params");
      return;
    }
  }
  if (!Wire.begin(sda, scl, hz)) {
    Wire.end();
    error(id, "bus_error");
    return;
  }
  ReleaseBus release;
  Wire.setTimeOut(30);
  char result[100];
  size_t len = 0;
  bool any = false;
  if (!test)
    len = snprintf(result, sizeof(result), "{\"acks\":[");
  for (uint8_t a : ADDRESSES) {
    if (test && address != a)
      continue;
    Wire.beginTransmission(a);
    uint8_t rc = Wire.endTransmission(true);
    if (rc != 0 && rc != 2) {
      error(id, rc == 5 ? "bus_timeout" : "bus_error");
      return;
    }
    if (!test) {
      if (rc == 0) {
        len += snprintf(result + len, sizeof(result) - len, "%s%u",
                        any ? "," : "", a);
        any = true;
      }
      continue;
    }
    char identity[8] = "null";
    if (rc == 0 && !oled) {
      Wire.beginTransmission(a);
      if (Wire.write(uint8_t(0x75)) != 1) {
        Wire.endTransmission(
            true); // finish transaction and release the Wire lock
        error(id, "bus_error");
        return;
      }
      if (Wire.endTransmission(false) != 0 ||
          Wire.requestFrom(a, size_t(1), true) != 1) {
        error(id, "bus_error");
        return;
      }
      int b = Wire.read();
      if (b < 0) {
        error(id, "bus_error");
        return;
      }
      snprintf(identity, sizeof(identity), "%d", b);
    }
    snprintf(result, sizeof(result),
             "{\"address\":%u,\"ack\":%s,\"identity\":%s}", a,
             rc == 0 ? "true" : "false", identity);
  }
  if (!test)
    snprintf(result + len, sizeof(result) - len, "]}");
  ok(id, result);
}
void handle() { // Limit nesting before invoking the SDK JSON parser. Only ASCII
                // tokens are used in v1.
  int depth = 0;
  bool quote = false;
  for (size_t i = 0; i < used; i++) {
    unsigned char c = line[i];
    if (c == '\\' || c < 32 || c > 126) {
      error(0, "invalid_request");
      return;
    }
    if (c == '"')
      quote = !quote;
    if (!quote) {
      if (c == '{' || c == '[')
        depth++;
      if (c == '}' || c == ']')
        depth--;
      if (depth < 0 || depth > 3) {
        error(0, "invalid_request");
        return;
      }
    }
  }
  if (quote || depth != 0) {
    error(0, "invalid_request");
    return;
  }
  std::unique_ptr<cJSON, decltype(&cJSON_Delete)> root(
      cJSON_ParseWithOpts(line, nullptr, true), cJSON_Delete);
  auto j = root.get();
  unsigned id = 0, version = 0;
  if (!keys(j, {"protocol", "request_id", "command", "params"}) ||
      !number(field(j, "request_id"), UINT32_MAX, id) || id == 0 ||
      !number(field(j, "protocol"), 1, version) || version != 1) {
    error(id, "invalid_request");
    return;
  }
  auto cmd = field(j, "command"), p = field(j, "params");
  if (!cJSON_IsString(cmd) || !cJSON_IsObject(p)) {
    error(id, "invalid_request");
    return;
  }
  bool scan = is(cmd, "I2C_SCAN"), test = is(cmd, "SENSOR_TEST");
  bool gpio = is(cmd, "GPIO_INPUT"), hello = is(cmd, "HELLO");
  if (id == lastRequest || (!hello && greeted && id < lastRequest)) {
    error(id, "duplicate_request");
    return;
  }
  if (!hello && !greeted) {
    error(id, "hello_required");
    return;
  }
  lastRequest = id;
  if (!scan && !test && !gpio && !keys(p, {})) {
    error(id, "invalid_params");
    return;
  }
  char r[512];
  if (is(cmd, "HELLO")) {
    greeted = true;
    snprintf(r, sizeof(r),
             "{\"agent\":\"ESPDOCTOR\",\"firmware_version\":\"%s\",\"family\":"
             "\"%s\",\"capabilities\":%s}",
             VERSION, FAMILY, CAPS);
  } else if (!greeted) {
    error(id, "hello_required");
    return;
  } else if (is(cmd, "PING")) {
    ok(id, "{\"pong\":true}");
    return;
  } else if (is(cmd, "CAPABILITIES")) {
    snprintf(r, sizeof(r), "{\"capabilities\":%s}", EXTENDED_CAPS);
  } else if (is(cmd, "SYSTEM_INFO")) {
    snprintf(r, sizeof(r),
             "{\"family\":\"%s\",\"sdk\":\"%s\",\"revision\":%u,\"cores\":%u,"
             "\"cpu_mhz\":%u,\"uptime_ms\":%llu,\"reset_reason\":%u}",
             FAMILY, ESP.getSdkVersion(), ESP.getChipRevision(),
             ESP.getChipCores(), ESP.getCpuFreqMHz(),
             (unsigned long long)(esp_timer_get_time() / 1000),
             unsigned(esp_reset_reason()));
  } else if (is(cmd, "MEMORY_INFO")) {
    multi_heap_info_t h{}, ps{};
    heap_caps_get_info(&h, MALLOC_CAP_INTERNAL | MALLOC_CAP_8BIT);
    heap_caps_get_info(&ps, MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT);
    snprintf(
        r, sizeof(r),
        "{\"heap_total\":%u,\"heap_free\":%u,\"heap_min\":%u,\"heap_largest\":%"
        "u,\"flash_reported\":%u,\"psram_usable\":%u,\"psram_free\":%u}",
        unsigned(h.total_allocated_bytes + h.total_free_bytes),
        unsigned(h.total_free_bytes), unsigned(h.minimum_free_bytes),
        unsigned(h.largest_free_block), ESP.getFlashChipSize(),
        unsigned(ps.total_free_bytes + ps.total_allocated_bytes),
        unsigned(ps.total_free_bytes));
  } else if (gpio) {
    unsigned pin;
    if (!keys(p, {"pin"}) || !number(field(p, "pin"), 48, pin) ||
        !allowedPin(pin)) {
      error(id, "invalid_params");
      return;
    }
    pinMode(pin, INPUT);
    unsigned flips = 0, last = digitalRead(pin) != 0;
    uint32_t start = millis();
    for (unsigned i = 0; i < 20; i++) {
      delay(5);
      unsigned v = digitalRead(pin) != 0;
      flips += v != last;
      last = v;
    }
    snprintf(r, sizeof(r),
             "{\"pin\":%u,\"last\":%u,\"elapsed_ms\":%u,\"samples\":21,"
             "\"transitions\":%u}",
             pin, last, unsigned(millis() - start), flips);
  } else if (scan || test) {
    peripheral(id, p, test);
    return;
  } else {
    error(id, "unknown_command");
    return;
  }
  ok(id, r);
}
} // namespace
void setup() { Serial.begin(115200); }
void loop() {
  if (millis() - lastBeacon >= 1000) {
    Serial.println("{\"protocol\":1,\"event\":\"ESPDOCTOR_AGENT_READY\"}");
    lastBeacon = millis();
  }
  for (int budget = 0; budget < 128 && Serial.available(); budget++) {
    int c = Serial.read();
    if (c < 0)
      break;
    if (c == '\n') {
      if (discard) {
        error(0, "invalid_request");
      } else {
        if (used && line[used - 1] == '\r')
          used--;
        line[used] = 0;
        handle();
      }
      used = 0;
      discard = false;
    } else if (!discard) {
      if (used >= sizeof(line) - 1 || c == 0)
        discard = true;
      else
        line[used++] = char(c);
    }
  }
  delay(1);
}
