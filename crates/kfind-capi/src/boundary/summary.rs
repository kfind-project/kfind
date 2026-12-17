use super::guard;
use kfind::{
    InputScope, PrecisionProfile, SearchEnumeration, SearchMatcher, SearchStatus, SourceOptions,
};
use std::ffi::c_char;

#[repr(C)]
pub struct Summary {
    count: usize,
    enumeration: *const c_char,
    verification: *const c_char,
    precision_profile: *const c_char,
    matched: u8,
    presentation_limited: u8,
}

// 집계는 오류 버퍼도 만들지 않으므로 ABI 상태 번호만 반환한다.
unsafe fn utf8<'a>(ptr: *const u8, len: usize) -> Result<&'a str, i32> {
    if len == 0 {
        return Ok("");
    }
    if ptr.is_null() || len > isize::MAX as usize {
        return Err(1);
    }
    // SAFETY: 호출자는 한 할당 내의 len 바이트를 호출 동안 읽기 전용으로 유지한다.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(ptr, len) }).map_err(|_| 2)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_count(
    matcher: *const SearchMatcher,
    text: *const u8,
    text_len: usize,
    scope: i32,
    extension: *const u8,
    extension_len: usize,
    limit: *const usize,
    out: *mut Summary,
) -> i32 {
    if matcher.is_null() || out.is_null() {
        return 1;
    }
    guard(6, || {
        // SAFETY: 헤더 계약에 따라 핸들과 입력 및 선택적 한도는 호출 동안 유효하다.
        let (matcher, text, extension, limit) = unsafe {
            (
                &*matcher,
                utf8(text, text_len),
                utf8(extension, extension_len),
                limit.as_ref().copied(),
            )
        };
        let (text, extension) = match (text, extension) {
            (Ok(t), Ok(e)) => (t, e),
            (Err(code), _) | (_, Err(code)) => return code,
        };
        let scope = match scope {
            0 => InputScope::Auto,
            1 => InputScope::Raw,
            2 => InputScope::Text,
            3 => InputScope::Comments,
            _ => return 1,
        };
        let mut count = 0usize;
        let p = matcher.visit_matches(
            text,
            SourceOptions {
                scope,
                extension,
                limit,
                details: false,
            },
            |_| {
                count += 1;
                true
            },
        );
        let summary = Summary {
            count,
            matched: u8::from(count != 0),
            enumeration: match p.enumeration {
                SearchEnumeration::Complete => c"complete",
                SearchEnumeration::Limited => c"limited",
                SearchEnumeration::Stopped => c"stopped",
                _ => return 6,
            }
            .as_ptr(),
            verification: match p.verification {
                SearchStatus::Complete => c"complete",
                SearchStatus::Partial => c"partial",
                SearchStatus::MissingResource => c"missing-resource",
                SearchStatus::VerificationLimit => c"verification-limit",
                SearchStatus::Unsupported => c"unsupported",
                SearchStatus::Failed => c"failed",
            }
            .as_ptr(),
            precision_profile: match p.precision_profile {
                None => std::ptr::null(),
                Some(PrecisionProfile::Syntax) => c"syntax".as_ptr(),
                Some(PrecisionProfile::SyntaxAndFrames) => c"syntax-and-frames".as_ptr(),
            },
            presentation_limited: u8::from(p.presentation_limited),
        };
        // SAFETY: out은 정렬되고 입력과 겹치지 않는 호출자 소유 슬롯이다.
        unsafe { out.write(summary) };
        0
    })
}
