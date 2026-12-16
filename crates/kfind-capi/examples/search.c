#include "kfind.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void check(kfind_status status, kfind_buffer **error) {
    if (status) {
        if (*error) {
            fwrite(kfind_buffer_data(*error), 1, kfind_buffer_len(*error), stderr);
            kfind_buffer_free(*error);
        }
        exit(status);
    }
    assert(!*error);
}

/* 첫 인자는 절대 data_dir를 포함한 JSON, 두 번째는 반복 횟수다. */
int main(int argc, char **argv) {
    kfind_engine *engine;
    kfind_matcher *matcher;
    kfind_buffer *error, *result;
    const char *query = "v:걷다";
    const char *text = "길을 걸었다.";
    assert(argc >= 2 && kfind_abi_version() == 1);
    check(kfind_engine_new((const uint8_t *)argv[1], strlen(argv[1]), &engine, &error), &error);
    check(kfind_compile(engine, (const uint8_t *)query, strlen(query), NULL, 0, &matcher, &error), &error);
    kfind_engine_free(engine);
    int n = argc > 2 ? atoi(argv[2]) : 1;
    for (int i = 0; i < n; ++i) {
        check(kfind_search(matcher, (const uint8_t *)text, strlen(text), NULL, 0, &result, &error), &error);
        if (i + 1 < n) kfind_buffer_free(result);
    }
    kfind_matcher_free(matcher);
    if (n > 0) {
        fwrite(kfind_buffer_data(result), 1, kfind_buffer_len(result), stdout);
        kfind_buffer_free(result);
    }
    return 0;
}
