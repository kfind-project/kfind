#ifndef KFIND_H
#define KFIND_H
#include <stdint.h>
#include <stddef.h>
#ifdef _WIN32
#ifdef KFIND_EXPORTS
#define KFIND_API __declspec(dllexport)
#else
#define KFIND_API __declspec(dllimport)
#endif
#define KFIND_CALL __cdecl
#else
#define KFIND_API
#define KFIND_CALL
#endif
#ifdef __cplusplus
extern "C" {
#endif
typedef struct kfind_engine kfind_engine;
typedef struct kfind_matcher kfind_matcher;
typedef struct kfind_buffer kfind_buffer;
typedef int32_t kfind_status;
enum {
    KFIND_OK = 0, KFIND_ARGUMENT = 1, KFIND_UTF8 = 2, KFIND_QUERY = 3,
    KFIND_RESOURCE = 4, KFIND_POLICY = 5, KFIND_INTERNAL = 6
};
/* 버전 문자열은 정적 NUL 종료 ASCII다. */
KFIND_API uint32_t KFIND_CALL kfind_abi_version(void);
KFIND_API const char *KFIND_CALL kfind_version(void);
/* 입력은 호출 동안 유효한 UTF-8 바이트다. NULL은 길이 0에서만 허용한다.
 * out과 error는 서로 및 입력과 겹치지 않는 정렬된 필수 쓰기 슬롯이다.
 * 성공하면 out, 실패하면 가능한 경우 error에 소유권을 돌려준다.
 * 동일 핸들의 접근과 해제를 직렬화한다. 매처와 버퍼는 부모 해제 후에도 유효하다.
 * 잘못된 주소와 길이, 해제 후 사용, 이중 해제는 호출자 계약 위반이다. */
KFIND_API kfind_status KFIND_CALL kfind_engine_new(
    const uint8_t *config, size_t len, kfind_engine **out, kfind_buffer **error);
KFIND_API kfind_status KFIND_CALL kfind_engine_resources(
    const kfind_engine *engine, kfind_buffer **out, kfind_buffer **error);
KFIND_API kfind_status KFIND_CALL kfind_compile(
    kfind_engine *engine, const uint8_t *query, size_t query_len,
    const uint8_t *options, size_t options_len, kfind_matcher **out, kfind_buffer **error);
KFIND_API kfind_status KFIND_CALL kfind_search(
    const kfind_matcher *matcher, const uint8_t *text, size_t text_len,
    const uint8_t *options, size_t options_len, kfind_buffer **out, kfind_buffer **error);
enum {
    KFIND_SCOPE_AUTO = 0, KFIND_SCOPE_RAW = 1, KFIND_SCOPE_TEXT = 2, KFIND_SCOPE_COMMENTS = 3
};
typedef struct {
    size_t count;
    const char *enumeration;
    const char *verification;
    const char *precision_profile;
    uint8_t matched;
    uint8_t presentation_limited;
} kfind_summary;
/* text와 extension은 UTF-8이다. limit은 NULL이면 무제한, 1이면 첫 일치에서 멈춘다.
 * out은 입력과 겹치지 않는 호출자 소유 필수 슬롯이다. KFIND_OK일 때만 읽는다.
 * 상태 문자열은 정적이며 precision_profile은 미사용 시 NULL이다.
 * 검증 미완료도 KFIND_OK로 반환하므로 verification을 별도로 확인한다. */
KFIND_API kfind_status KFIND_CALL kfind_count(
    const kfind_matcher *matcher, const uint8_t *text, size_t text_len,
    int32_t scope, const uint8_t *extension, size_t extension_len,
    const size_t *limit, kfind_summary *out);
/* 버퍼 해제 전까지 len 바이트만 읽는다. NUL 종료를 가정하지 않는다.
 * 각 소유 객체를 같은 라이브러리로 한 번 해제한다. free(NULL)은 허용한다. */
KFIND_API const uint8_t *KFIND_CALL kfind_buffer_data(const kfind_buffer *buffer);
KFIND_API size_t KFIND_CALL kfind_buffer_len(const kfind_buffer *buffer);
KFIND_API void KFIND_CALL kfind_buffer_free(kfind_buffer *buffer);
KFIND_API void KFIND_CALL kfind_matcher_free(kfind_matcher *matcher);
KFIND_API void KFIND_CALL kfind_engine_free(kfind_engine *engine);
#ifdef __cplusplus
}
#endif
#endif
