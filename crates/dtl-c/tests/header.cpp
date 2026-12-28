// Checks that C++ accepts the header and can link to it.
#include "dtl.h"

int main() {
    dtl_engine *engine = dtl_engine_new();
    dtl_value *one = dtl_text("(: 2 * 3 :)", 11);
    dtl_value *result = dtl_apply(engine, nullptr, one, nullptr, 0, nullptr, nullptr);
    int64_t six = 0;
    bool right = dtl_value_int(result, &six) && six == 6;
    dtl_value_free(result);
    dtl_value_free(one);
    dtl_engine_free(engine);
    return right ? 0 : 1;
}
