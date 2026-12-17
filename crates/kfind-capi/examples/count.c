#include "kfind.h"
#include <assert.h>
#include <string.h>

int main(int argc, char **argv) {
    kfind_engine *engine;
    kfind_matcher *matcher;
    kfind_buffer *error;
    kfind_summary out;
    const char *query = "v:걷다";
    const char *text = "걸었다. 걸었다.";
    const size_t one = 1;
    assert(argc == 2);
    kfind_status status = kfind_engine_new((const uint8_t *)argv[1], strlen(argv[1]), &engine, &error);
    assert(status == KFIND_OK);
    status = kfind_compile(engine, (const uint8_t *)query, strlen(query), NULL, 0, &matcher, &error);
    assert(status == KFIND_OK);
    kfind_engine_free(engine);
    status = kfind_count(matcher, (const uint8_t *)text, strlen(text), KFIND_SCOPE_RAW, NULL, 0, &one, &out);
    assert(status == KFIND_OK && out.count == 1 && out.matched);
    assert(!strcmp(out.enumeration, "limited") && !strcmp(out.verification, "complete"));
    /* 잘못된 UTF-8은 실행 오류로 구분하고 같은 매처를 다시 사용한다. */
    const uint8_t invalid = 0xff;
    status = kfind_count(matcher, &invalid, 1, KFIND_SCOPE_RAW, NULL, 0, NULL, &out);
    assert(status == KFIND_UTF8);
    status = kfind_count(matcher, (const uint8_t *)text, strlen(text), KFIND_SCOPE_RAW, NULL, 0, NULL, &out);
    kfind_matcher_free(matcher);
    assert(status == KFIND_OK && out.count == 2 && out.matched);
    assert(!strcmp(out.enumeration, "complete") && !strcmp(out.verification, "complete"));
    assert(!out.presentation_limited && !out.precision_profile);
    return 0;
}
