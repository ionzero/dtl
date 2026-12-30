/* Uses the C interface as a host would. tests/interface.rs builds and runs it. */
#include "dtl.h"

#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define S(text) (text), strlen(text)
#define CHECK(what) \
    do { if (!(what)) { printf("line %d: %s\n", __LINE__, #what); failures++; } } while (0)

static int failures = 0;

/* Runs a transform on JSON. The result is JSON, or an error code and message. */
static char *run(dtl_engine *engine, const char *input, const char *source, dtl_options *options) {
    dtl_error *error = NULL;
    dtl_value *data = dtl_from_json(S(input), NULL);
    dtl_value *transform = dtl_text(S(source));
    dtl_value *result = dtl_apply(engine, data, transform, NULL, 0, options, &error);
    size_t length;
    char *out;
    if (result) {
        dtl_value *json = dtl_to_json(result);
        const char *text = dtl_value_text(json, &length);
        out = calloc(1, length + 16);
        if (text) memcpy(out, text, length); else strcpy(out, "undefined");
        dtl_value_free(json);
    } else {
        const char *message = dtl_error_message(error, &length);
        out = calloc(1, length + 16);
        sprintf(out, "%d ", (int)dtl_error_get_code(error));
        memcpy(out + strlen(out), message, length);
    }
    dtl_value_free(data);
    dtl_value_free(transform);
    dtl_value_free(result);
    dtl_error_free(error);
    return out;
}

static void expect(int line, dtl_engine *engine, const char *input, const char *source,
                   dtl_options *options, const char *expected) {
    char *actual = run(engine, input, source, options);
    if (strcmp(actual, expected)) {
        printf("line %d: %s\n  gave     %s\n  expected %s\n", line, source, actual, expected);
        failures++;
    }
    free(actual);
}
#define EXPECT(engine, input, source, options, expected) \
    expect(__LINE__, engine, input, source, options, expected)

static void values(void) {
    dtl_value *object = dtl_object(), *list = dtl_array(), *key, *value, *found;
    int64_t whole = 0;
    double real = 0;
    size_t length = 9;
    CHECK(dtl_array_push(list, dtl_number_from_int(INT64_MIN)));
    CHECK(dtl_array_push(list, dtl_number_from_double(0.5)));
    CHECK(dtl_array_push(list, dtl_number_from_text(S("123456789012345678901234567890.5"))));
    CHECK(dtl_array_push(list, dtl_bytes((const uint8_t *)"\0\xff", 2)));
    CHECK(dtl_array_push(list, NULL)); /* undefined */
    CHECK(dtl_object_set(object, S("list"), list));
    CHECK(dtl_object_set(object, S("a"), dtl_boolean(true)));
    CHECK(dtl_object_set(object, S("a"), dtl_null()));

    CHECK(dtl_value_kind(object) == DTL_OBJECT && dtl_value_length(object) == 2);
    CHECK(dtl_object_entry(object, 1, &key, &value));
    CHECK(!strncmp(dtl_value_text(key, &length), "a", 1) && length == 1);
    CHECK(dtl_value_kind(value) == DTL_NULL);
    dtl_value_free(key);
    dtl_value_free(value);
    CHECK(!dtl_object_entry(object, 2, &key, &value));

    list = dtl_object_get(object, S("list"));
    dtl_value_free(object); /* What was read from it is still valid. */
    CHECK(dtl_value_length(list) == 5);
    found = dtl_array_get(list, 0);
    CHECK(dtl_value_int(found, &whole) && whole == INT64_MIN);
    dtl_value_free(found);
    found = dtl_array_get(list, 1);
    CHECK(!dtl_value_int(found, &whole) && dtl_value_double(found, &real) && real == 0.5);
    dtl_value_free(found);
    found = dtl_array_get(list, 2);
    value = dtl_value_number_text(found);
    CHECK(!strncmp(dtl_value_text(value, &length), "123456789012345678901234567890.5", length));
    CHECK(length == 32);
    dtl_value_free(value);
    dtl_value_free(found);
    found = dtl_array_get(list, 3);
    CHECK(dtl_value_bytes(found, &length)[1] == 0xff && length == 2);
    CHECK(dtl_value_text(found, &length) == NULL && length == 0);
    dtl_value_free(found);
    found = dtl_array_get(list, 99);
    CHECK(dtl_value_kind(found) == DTL_UNDEFINED);
    dtl_value_free(found);
    dtl_value_free(list);
}

static void mistakes(void) {
    dtl_error *error = NULL;
    dtl_value *number = dtl_number_from_int(1), *nested = dtl_array();
    size_t length;
    int level;
    CHECK(dtl_text("\xff", 1) == NULL);
    CHECK(!dtl_array_push(number, dtl_object()) && !dtl_object_set(number, S("a"), dtl_null()));
    CHECK(!dtl_array_push(NULL, dtl_null()));
    CHECK(dtl_apply(NULL, number, number, NULL, 0, NULL, &error) == NULL);
    CHECK(dtl_error_get_code(error) == DTL_ERROR_ARGUMENT);
    dtl_error_free(error);
    CHECK(dtl_from_json(S("{\"a\":"), &error) == NULL);
    CHECK(dtl_error_get_code(error) == DTL_ERROR_JSON && dtl_error_message(error, &length));
    dtl_error_free(error);
    CHECK(dtl_value_kind(NULL) == DTL_UNDEFINED && dtl_value_length(NULL) == 0);
    dtl_value_free(NULL);
    for (level = 0; level < 600; level++) {
        dtl_value *outer = dtl_array();
        bool fits = dtl_array_push(outer, nested);
        CHECK(fits == (level < 500));
        nested = outer;
        if (!fits) break;
    }
    dtl_value_free(nested);
    dtl_value_free(number);
}

static int64_t fixed_clock(void *data) { return *(int64_t *)data; }
static void sevens(void *data, uint8_t *buffer, size_t length) {
    (void)data;
    memset(buffer, 7, length);
}
static void remember(void *data, const char *label, size_t length, const dtl_value *value) {
    int64_t number = 0;
    dtl_value_int(value, &number);
    sprintf(data, "%.*s=%d", (int)length, label, (int)number);
}

static void remember_advice(void *data, const char *advice, size_t length) {
    sprintf(data, "%.*s", (int)length, advice);
}

static void advice_and_threads(void) {
    dtl_engine *engine = dtl_engine_new();
    dtl_options *options = dtl_options_new(engine);
    char seen[100] = "";
    const char *sum = "(: reduce(map(1..5000 '(: $item * 2 :)') '(: $memo + $item :)' 0) :)";

    dtl_options_set_warn(options, remember_advice, seen);
    EXPECT(engine, "[5]", "(: map($. '(: $index :)') :)", options, "[0]");
    CHECK(!strcmp(seen, "$index is deprecated, use @index: (: $index :)"));

    CHECK(dtl_options_set(options, DTL_THREADS, 4) && dtl_options_set(options, DTL_BATCH_SIZE, 10));
    EXPECT(engine, "1", sum, options, "25005000");
    CHECK(dtl_engine_set(engine, DTL_THREADS, 2));
    EXPECT(engine, "1", sum, NULL, "25005000");
    dtl_options_free(options);
    dtl_engine_free(engine);
}

static void running(void) {
    dtl_engine *engine = dtl_engine_new();
    dtl_options *options = dtl_options_new(engine);
    int64_t now = 1446002614265;
    char seen[50] = "";
    dtl_error *error;

    EXPECT(engine, "{\"price\":5}", "(: $price * 2 & ' USD' :)", NULL, "\"10 USD\"");
    EXPECT(engine, "{\"a\":[1,{\"b\":null}]}", "(: $. :)", NULL, "{\"a\":[1,{\"b\":null}]}");
    EXPECT(engine, "0.1", "(: $. + 0.2 :)", NULL, "0.3");
    EXPECT(engine, "1", "(: $x.y :)", NULL, "undefined");
    EXPECT(engine, "1", "(: 1 + :)", NULL, "10 unexpected end of expression at line 1, column 6 in: 1 +");
    EXPECT(engine, "1", "(: nope() :)", NULL, "12 unknown helper nope()");

    CHECK(dtl_options_set(options, DTL_TETCHY, 1) && !dtl_options_set(options, 99, 1));
    CHECK(dtl_options_set_timezone(options, S("America/Denver")));
    dtl_options_set_clock(options, fixed_clock, &now);
    dtl_options_set_random(options, sevens, NULL);
    dtl_options_set_debug(options, remember, seen);
    EXPECT(engine, "1", "(: strftime('%F %T' now()) :)", options, "\"2015-10-27 21:23:34\"");
    EXPECT(engine, "1", "(: uuid() :)", options, "\"07070707-0707-4707-8707-070707070707\"");
    EXPECT(engine, "1", "(: debug('n' 42) :)", options, "42");
    CHECK(!strcmp(seen, "n=42"));
    EXPECT(engine, "1", "(: 1 + 'x' :)", options, "30 cannot use this string value as number");

    CHECK(dtl_engine_set(engine, DTL_MAX_VALUE_SIZE, 1000));
    EXPECT(engine, "1", "(: repeat(60 'ab' '(: $. & $. :)') :)", NULL,
           "24 data is larger than 1000 bytes, the limit set by max_value_size");
    CHECK(dtl_engine_set(engine, DTL_TIME_LIMIT_MS, 20));
    EXPECT(engine, "1", "(: repeat(1000000000 1 'x') :)", NULL, "20 took longer than 20ms");

    error = dtl_engine_set_timezone(engine, S("America/Dever"));
    CHECK(dtl_error_get_code(error) == DTL_ERROR_TIMEZONE);
    dtl_error_free(error);
    CHECK(dtl_engine_set_timezone(engine, S("Asia/Tokyo")) == NULL);
    EXPECT(engine, "1", "(: @timezone :)", NULL, "\"Asia/Tokyo\"");
    dtl_options_free(options);
    dtl_engine_free(engine);
}

static void named_transforms_and_validation(void) {
    dtl_engine *engine = dtl_engine_new();
    const char *source = "{\"out\":\"(: $. -> other :)\",\"other\":{\"n\":\"(: $. + 1 :)\"},"
                         "\"bad\":\"(: 1 + :)\"}";
    dtl_value *transforms = dtl_from_json(S(source), NULL);
    dtl_value *five = dtl_number_from_int(5), *result, *n, *report, *errors;
    int64_t number = 0;
    result = dtl_apply(engine, five, transforms, S("other"), NULL, NULL);
    n = dtl_object_get(result, S("n"));
    CHECK(dtl_value_int(n, &number) && number == 6);
    report = dtl_validate(engine, transforms);
    errors = dtl_object_get(report, S("errors"));
    CHECK(dtl_value_length(errors) == 1);
    dtl_value_free(errors);
    dtl_value_free(report);
    dtl_value_free(n);
    dtl_value_free(result);
    dtl_value_free(five);
    dtl_value_free(transforms);
    dtl_engine_free(engine);
}

static dtl_value *shout(void *data, dtl_call *call, const dtl_value *const *args, size_t count) {
    size_t length;
    const char *text = dtl_value_text(args[0], &length);
    char out[100];
    (void)call;
    CHECK(count >= 1 && length < 90);
    return dtl_text(out, (size_t)sprintf(out, "%.*s%s", (int)length, text, (char *)data));
}
static dtl_value *broken(void *data, dtl_call *call, const dtl_value *const *args, size_t count) {
    (void)data, (void)args, (void)count;
    dtl_call_fail(call, S("the database is down"));
    return NULL;
}
static dtl_value *twice(void *data, dtl_call *call, const dtl_value *const *args, size_t count) {
    dtl_value *once, *result;
    (void)data;
    if (count < 2) return NULL;
    once = dtl_call_transform(call, args[0], args[1]);
    if (!once) return NULL;
    result = dtl_call_transform(call, once, args[1]);
    dtl_value_free(once);
    return result;
}
static dtl_value *stopper(void *data, dtl_call *call, const dtl_value *const *args, size_t count) {
    (void)data, (void)args, (void)count;
    dtl_options_stop(dtl_call_data(call));
    return NULL;
}
static void count_free(void *data) { (*(int *)data)++; }

static void helpers(void) {
    dtl_engine *engine = dtl_engine_new();
    int freed = 0;
    CHECK(dtl_engine_register(engine, S("shout"), DTL_TEXT, shout, "!", NULL));
    CHECK(dtl_engine_register(engine, S("broken"), DTL_ANY, broken, NULL, NULL));
    CHECK(dtl_engine_register(engine, S("twice"), DTL_ANY, twice, NULL, NULL));
    CHECK(dtl_engine_register(engine, S("tz_offset"), DTL_TEXT, broken, &freed, count_free));
    CHECK(!dtl_engine_register(engine, S("x"), 77, broken, NULL, NULL));
    EXPECT(engine, "1", "(: shout('hey') & shout(5) & shout($missing) :)", NULL, "\"hey!5!\"");
    EXPECT(engine, "1", "(: broken() :)", NULL, "13 helper broken() failed: the database is down");
    EXPECT(engine, "3", "(: twice($. '(: $. * 5 :)') :)", NULL, "75");
    EXPECT(engine, "3", "(: twice($. '(: nope() :)') :)", NULL, "12 unknown helper nope()");
    EXPECT(engine, "3", "(: twice($.) :)", NULL, "undefined");
    EXPECT(engine, "3", "(: tz_offset('UTC') :)", NULL,
           "13 helper tz_offset() failed: the database is down");
    CHECK(freed == 0);
    dtl_engine_free(engine);
    CHECK(freed == 1);
}

static void stopping(void) {
    dtl_engine *engine = dtl_engine_new();
    dtl_options *options = dtl_options_new(engine);
    dtl_options_set_data(options, options);
    CHECK(dtl_engine_register(engine, S("stopper"), DTL_ANY, stopper, NULL, NULL));
    EXPECT(engine, "1", "(: [stopper() (1 + 1)] :)", options, "25 stopped");
    EXPECT(engine, "1", "(: 1 + 1 :)", options, "25 stopped");
    EXPECT(engine, "1", "(: [stopper() (1 + 1)] :)", NULL, "[null,2]");
    dtl_options_free(options);
    dtl_engine_free(engine);
}

/* A table of a million rows that is never built: {"rows": [{"id": 0, ...}]}. */
typedef struct {
    int reads;
    int fail_at;
} table;

static dtl_value *table_read(void *data, dtl_read *question, const dtl_step *path, size_t count) {
    table *rows = data;
    rows->reads++;
    if (rows->reads == rows->fail_at) {
        dtl_read_fail(question, S("the connection was lost"));
    } else if (count == 0) {
        dtl_read_object(question);
    } else if (count == 1 && path[0].key_length == 4 && !memcmp(path[0].key, "rows", 4)) {
        dtl_read_array(question, 1000000);
    } else if (count == 2 && path[1].key == NULL) {
        dtl_value *row = dtl_object(); /* A whole row at once. */
        dtl_object_set(row, S("id"), dtl_number_from_int((int64_t)path[1].index));
        return row;
    }
    return NULL;
}
static dtl_value *table_keys(void *data, dtl_read *question, const dtl_step *path, size_t count) {
    dtl_value *keys = dtl_array();
    (void)data, (void)question, (void)path, (void)count;
    dtl_array_push(keys, dtl_text(S("rows")));
    return keys;
}

static void ask_table(int line, const char *source, int fail_at, const char *expected, int reads) {
    dtl_engine *engine = dtl_engine_new();
    dtl_value *transform = dtl_text(S(source)), *result, *json;
    dtl_error *error = NULL;
    table rows = {0, 0};
    const char *text;
    size_t length;
    rows.fail_at = fail_at;
    result = dtl_apply_host(engine, table_read, table_keys, &rows, transform, NULL, 0, NULL, &error);
    json = dtl_to_json(result);
    text = result ? dtl_value_text(json, &length) : dtl_error_message(error, &length);
    if (length != strlen(expected) || memcmp(text, expected, length) || rows.reads != reads) {
        printf("line %d: %s gave %.*s after %d reads\n", line, source, (int)length, text, rows.reads);
        failures++;
    }
    CHECK((dtl_error_get_code(error) == DTL_ERROR_HOST) == (fail_at > 0));
    dtl_value_free(json);
    dtl_value_free(result);
    dtl_value_free(transform);
    dtl_error_free(error);
    dtl_engine_free(engine);
}
#define ASK(source, fail_at, expected, reads) ask_table(__LINE__, source, fail_at, expected, reads)

static void host_control(void) {
    ASK("(: length($rows) :)", 0, "1000000", 2);
    ASK("(: $rows[-1].id + $rows[-1].id :)", 0, "1999998", 3);
    ASK("(: first($rows '(: $item.id > 2 :)') :)", 0, "{\"id\":3}", 6);
    ASK("(: [$rows.5 keys($.) $nothing] :)", 0, "[{\"id\":5},[\"rows\"],null]", 4);
    ASK("(: $rows.5.id || 'none' :)", 3, "the input could not be read: the connection was lost", 3);
}

static void *work(void *engine) {
    int n;
    for (n = 0; n < 300; n++) {
        char *result = run(engine, "[3,1,2]", "(: join(sort($.) '') =~ /^123$/ :)", NULL);
        if (strcmp(result, "true")) return "wrong";
        free(result);
    }
    return NULL;
}

static void threads(void) {
    dtl_engine *engine = dtl_engine_new();
    pthread_t workers[4];
    void *problem;
    int n;
    for (n = 0; n < 4; n++) pthread_create(&workers[n], NULL, work, engine);
    for (n = 0; n < 4; n++) {
        pthread_join(workers[n], &problem);
        CHECK(problem == NULL);
    }
    dtl_engine_free(engine);
}

int main(void) {
    CHECK(strcmp(dtl_version(), DTL_VERSION) == 0);
    values();
    mistakes();
    running();
    advice_and_threads();
    named_transforms_and_validation();
    helpers();
    stopping();
    host_control();
    threads();
    printf("%d failures\n", failures);
    return failures > 0;
}
