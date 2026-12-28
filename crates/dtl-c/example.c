/* Runs one transform.
 *
 *   cc example.c $(pkg-config --cflags --libs dtl) -o example && ./example
 */
#include <dtl.h>
#include <stdio.h>
#include <string.h>

int main(void) {
    const char *json = "{\"price\": 2.5, \"quantity\": 4}";
    const char *expression = "(: $price * $quantity :)";

    dtl_engine *engine = dtl_engine_new();
    dtl_error *error = NULL;
    dtl_value *input = dtl_from_json(json, strlen(json), &error);
    dtl_value *transform = dtl_text(expression, strlen(expression));
    dtl_value *result = dtl_apply(engine, input, transform, NULL, 0, NULL, &error);

    size_t length;
    if (result) {
        dtl_value *text = dtl_to_json(result);
        const char *start = dtl_value_text(text, &length);
        /* There is no text if the result is undefined. */
        printf("%.*s\n", (int)length, start ? start : "");
        dtl_value_free(text);
    } else {
        const char *message = dtl_error_message(error, &length);
        fprintf(stderr, "%.*s\n", (int)length, message);
    }

    int failed = result == NULL;
    dtl_error_free(error);
    dtl_value_free(result);
    dtl_value_free(transform);
    dtl_value_free(input);
    dtl_engine_free(engine);
    return failed;
}
