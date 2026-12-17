/* Standalone, non-setuid, no arguments or account selection by the browser. */
#include "verify.h"
#include <pwd.h>
#include <sys/stat.h>
#include <sys/prctl.h>

int main(void) {
    struct stat file;
    if (getuid() == 0 || getuid() != geteuid() || getgid() != getegid() ||
        prctl(PR_SET_DUMPABLE, 0) != 0 ||
        lstat("/etc/pam.d/atomos-entry", &file) != 0 ||
        !S_ISREG(file.st_mode) || file.st_uid != 0 || (file.st_mode & 0022))
        return EXIT_FAILURE;

    struct passwd *user = getpwuid(getuid());
    if (!user || !user->pw_name || strlen(user->pw_name) > 64) return EXIT_FAILURE;
    char owner[65];
    strcpy(owner, user->pw_name);
    alarm(4);
    return check_input(owner, "/etc/pam.d");
}
