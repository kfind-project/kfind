use super::{engine::State, *};
use kfind::SearchMatcher;
use std::{
    ffi::c_char,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr::null_mut,
};

mod summary;

type Buffer = Vec<u8>;
type Slot<T> = *mut *mut T;

#[unsafe(no_mangle)]
pub extern "C" fn kfind_abi_version() -> u32 {
    1
}
#[unsafe(no_mangle)]
pub extern "C" fn kfind_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(payload) => {
            // 외부 panic payload의 Drop도 패닉을 일으킬 수 있다.
            if let Err(second) = catch_unwind(AssertUnwindSafe(|| drop(payload))) {
                std::mem::forget(second)
            }
            fallback
        }
    }
}
// 내부 호출은 모두 공개 헤더의 포인터 계약을 따르는 진입점에 한정한다.
unsafe fn input<'a>(p: *const u8, n: usize) -> Result<&'a str> {
    if n == 0 {
        return Ok("");
    }
    if p.is_null() {
        return Err(fail(1, "null input with nonzero length"));
    }
    if n > isize::MAX as usize {
        return Err(fail(1, "input length overflow"));
    }
    // SAFETY: 호출자가 한 할당 내 n바이트를 호출 동안 읽기 전용으로 유지한다. u8 정렬은 1이다.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, n) }).map_err(|e| {
        let mut f = fail(2, e);
        f.1["offset"] = json!(e.valid_up_to());
        f
    })
}
fn missing() -> Failure {
    fail(1, "null handle")
}

unsafe fn run<T>(out: Slot<T>, error: Slot<Buffer>, f: impl FnOnce() -> Result<T>) -> i32 {
    // SAFETY: 각 비어 있지 않은 슬롯은 정렬된 포인터 하나를 쓸 수 있다. 동일 주소면 초기화 후 거절한다.
    unsafe {
        if !out.is_null() {
            out.write(null_mut())
        }
        if !error.is_null() {
            error.write(null_mut())
        }
    }
    if out.is_null() || error.is_null() || out.cast::<*mut Buffer>() == error {
        return 1;
    }
    guard(6, || {
        let result = guard(Err(Failure(6, Value::Null)), f);
        match result {
            Ok(v) => {
                // SAFETY: 별개인 필수 슬롯에 새 할당의 유일한 소유권을 넘긴다.
                unsafe { out.write(Box::into_raw(Box::new(v))) };
                0
            }
            Err(Failure(code, v)) => {
                let bytes = if v.is_null() {
                    br#"{"code":6,"message":"native panic"}"#.to_vec()
                } else {
                    v.to_string().into_bytes()
                };
                // SAFETY: 호출자 소유 오류 슬롯으로 독립된 버퍼를 이전한다.
                unsafe { error.write(Box::into_raw(Box::new(bytes))) };
                code
            }
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_engine_new(
    p: *const u8,
    n: usize,
    out: Slot<State>,
    err: Slot<Buffer>,
) -> i32 {
    // SAFETY: 헤더 계약상 슬롯은 쓰기 가능하며 입력과 분리되고 입력은 반환 전까지만 빌린다.
    unsafe { run(out, err, || State::new(input(p, n)?)) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_engine_resources(
    e: *const State,
    out: Slot<Buffer>,
    err: Slot<Buffer>,
) -> i32 {
    // SAFETY: 호출자가 살아 있는 정렬된 엔진과 별개 쓰기 슬롯을 제공하고 해제를 직렬화한다.
    unsafe { run(out, err, || Ok(e.as_ref().ok_or_else(missing)?.status())) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_compile(
    e: *mut State,
    q: *const u8,
    n: usize,
    o: *const u8,
    l: usize,
    out: Slot<SearchMatcher>,
    err: Slot<Buffer>,
) -> i32 {
    // SAFETY: 호출 동안 엔진은 독점 사용되며 입력 및 출력 슬롯과 겹치지 않는다. 입력은 저장하지 않는다.
    unsafe {
        run(out, err, || {
            e.as_mut()
                .ok_or_else(missing)?
                .compile(input(q, n)?, input(o, l)?)
        })
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_search(
    m: *const SearchMatcher,
    t: *const u8,
    n: usize,
    o: *const u8,
    l: usize,
    out: Slot<Buffer>,
    err: Slot<Buffer>,
) -> i32 {
    // SAFETY: 유효한 매처와 입력을 호출 동안만 읽고 분리된 슬롯에만 쓴다.
    unsafe {
        run(out, err, || {
            result::search(m.as_ref().ok_or_else(missing)?, input(t, n)?, input(o, l)?)
        })
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_buffer_data(b: *const Buffer) -> *const u8 {
    // SAFETY: 이 라이브러리에서 반환한 정렬된 버퍼는 free 전까지 불변이다.
    unsafe { b.as_ref() }.map_or(std::ptr::null(), Vec::as_ptr)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kfind_buffer_len(b: *const Buffer) -> usize {
    // SAFETY: 살아 있는 정렬된 버퍼를 호출 중 읽기만 한다.
    unsafe { b.as_ref() }.map_or(0, Vec::len)
}
macro_rules! release {
    ($name:ident,$t:ty) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(p: *mut $t) {
            if !p.is_null() {
                guard((), || {
                    // SAFETY: 동일 라이브러리의 Box::into_raw 결과를 다른 접근 종료 후 단 한 번 회수한다.
                    drop(unsafe { Box::from_raw(p) })
                })
            }
        }
    };
}
release!(kfind_buffer_free, Buffer);
release!(kfind_engine_free, State);
release!(kfind_matcher_free, SearchMatcher);

#[test]
fn panic_is_an_error() {
    let mut out = null_mut::<u8>();
    let mut err = null_mut();
    // SAFETY: 독립된 지역 슬롯 두 개를 호출 동안 대여하고 오류를 한 번 해제한다.
    unsafe {
        assert_eq!(run(&mut out, &mut err, || panic!("injected")), 6);
        assert!(out.is_null() && !err.is_null());
        kfind_buffer_free(err);
    }
}
