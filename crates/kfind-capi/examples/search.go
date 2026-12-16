package main

/*
#cgo CFLAGS: -I${SRCDIR}/../include
#cgo LDFLAGS: -L${SRCDIR}/../lib -lkfind_abi1
#include "kfind.h"
*/
import "C"
import (
	"fmt"
	"os"
	"unsafe"
)

func bytes(s string) (*C.uint8_t, C.size_t) {
	b := []byte(s)
	return (*C.uint8_t)(&b[0]), C.size_t(len(b))
}

func main() {
	var e *C.kfind_engine
	var m *C.kfind_matcher
	var err, out *C.kfind_buffer
	check := func(code C.kfind_status) {
		if code != 0 {
			defer C.kfind_buffer_free(err)
			panic(fmt.Sprintf("%d %s", code, C.GoStringN((*C.char)(unsafe.Pointer(C.kfind_buffer_data(err))), C.int(C.kfind_buffer_len(err)))))
		}
	}
	config, n := bytes(os.Args[1])
	check(C.kfind_engine_new(config, n, &e, &err))
	defer C.kfind_engine_free(e)
	query, n := bytes("v:걷다")
	check(C.kfind_compile(e, query, n, nil, 0, &m, &err))
	defer C.kfind_matcher_free(m)
	text, n := bytes("길을 걸었다.")
	check(C.kfind_search(m, text, n, nil, 0, &out, &err))
	defer C.kfind_buffer_free(out)
	fmt.Print(C.GoStringN((*C.char)(unsafe.Pointer(C.kfind_buffer_data(out))), C.int(C.kfind_buffer_len(out))))
}
