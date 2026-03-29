#include <math.h>
#include <stdint.h>
#include <stdio.h>

void writeln_int(int64_t x) {
    printf("%ld\n", x);
}

void write_int(int64_t x) {
    printf("%ld", x);
}

void writeln_real(double_t x) {
    printf("%lf\n", x);
}

void write_real(double_t x) {
    printf("%lf", x);
}

void writeln_bool(int x) {
    if (x) printf("true\n");
    else printf("false\n");
}

void write_bool(int x) {
    if (x) printf("true");
    else printf("false");
}

void writeln_str(char *x) {
    printf("%s\n", x);
}

void write_str(char *x) {
    printf("%s", x);
}

int64_t readln_int(int64_t *x) {
    return scanf("%ld", x);
}

int64_t readln_real(double_t *x) {
    return scanf("%lf", x);
}
