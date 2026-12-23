/* Declarations meshopt's stripped wasm32 math.h lacks; wasi-libc defines them. */
#ifdef __cplusplus
extern "C" {
#endif
float ceilf(float); float cosf(float); float floorf(float);
float frexpf(float, int *); float ldexpf(float, int); float log2f(float);
#ifdef __cplusplus
}
#endif
