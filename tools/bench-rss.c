/* Benchmark helper only, not part of the host CLI. Measure a fresh child,
 * not the high-water mark inherited from the Python measurement harness. */
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
int main(int argc, char **argv) {
    if (argc < 3) return 2;
    pid_t child = fork();
    if (child < 0) return 1;
    if (!child) { execv(argv[2], argv+2); _exit(127); }
    struct rusage ru; int status;
    if (wait4(child,&status,0,&ru)<0 || !WIFEXITED(status)) return 1;
    FILE *f = fopen(argv[1],"w"); if (!f) return 1;
    fprintf(f,"%ld\n",ru.ru_maxrss); fclose(f); return WEXITSTATUS(status);
}
