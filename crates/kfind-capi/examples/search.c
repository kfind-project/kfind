#include "kfind.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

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

/* 엔진 설정 JSON, 반복 횟수, 검색 옵션 JSON 순으로 받는다. */
int main(int argc, char **argv) {
    kfind_engine *engine;
    kfind_matcher *matcher;
    kfind_buffer *error, *result;
    const char *query = "v:걷다";
    const char *text = "길을 걸었다.";
    assert(argc >= 2 && kfind_abi_version() == 1);
    const char *options = argc > 3 ? argv[3] : NULL;
    size_t length = options ? strlen(options) : 0;
    clock_t start = clock();
    check(kfind_engine_new((const uint8_t *)argv[1], strlen(argv[1]), &engine, &error), &error);
    check(kfind_compile(engine, (const uint8_t *)query, strlen(query), NULL, 0, &matcher, &error), &error);
    kfind_engine_free(engine);
    clock_t ready = clock();
    int n = argc > 2 ? atoi(argv[2]) : 1;
    for (int i = 0; i < n; ++i) {
        check(kfind_search(matcher, (const uint8_t *)text, strlen(text), (const uint8_t *)options, length, &result, &error), &error);
        if (i + 1 < n) kfind_buffer_free(result);
    }
    if (options) {
        fprintf(stderr, "%.6f %.6f\n", (ready - start) * 1000.0 / CLOCKS_PER_SEC,
                (clock() - ready) * 1000.0 / CLOCKS_PER_SEC);
    }
    kfind_matcher_free(matcher);
    if (n > 0) {
        fwrite(kfind_buffer_data(result), 1, kfind_buffer_len(result), stdout);
        kfind_buffer_free(result);
    }
    return 0;
}
