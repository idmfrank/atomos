"""Compile the real helper, then test its shared code using only disposable PAM policy."""
from pathlib import Path
import os
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
DRIVER = r"""
#include "verify.h"
int main(void) { return check_input("fixture", "."); }
"""
MODULE = r"""
#include <security/pam_modules.h>
#include <security/pam_ext.h>
#include <string.h>
int pam_sm_authenticate(pam_handle_t *h, int flags, int argc, const char **argv) {
    const char *token = NULL;
    if (pam_get_authtok(h, PAM_AUTHTOK, &token, NULL) != PAM_SUCCESS ||
        !token || strcmp(token, "sample secret")) return PAM_AUTH_ERR;
    if (argc && !strcmp(argv[0], "rename")) return pam_set_item(h, PAM_USER, "other");
    return PAM_SUCCESS;
}
int pam_sm_acct_mgmt(pam_handle_t *h, int flags, int argc, const char **argv) {
    if (argc && !strcmp(argv[0], "expired")) return PAM_NEW_AUTHTOK_REQD;
    if (argc && !strcmp(argv[0], "rename")) return pam_set_item(h, PAM_USER, "other");
    return PAM_SUCCESS;
}
"""


def run():
    if os.getuid() == 0:
        raise SystemExit("Run as a regular user")
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp).resolve()
        cc = ["cc", "-std=gnu11", "-Wall", "-Wextra", "-Werror", "-I", str(HERE)]
        (path / "driver.c").write_text(DRIVER)
        (path / "module.c").write_text(MODULE)
        for source, binary, flags in [
            (HERE / "main.c", "helper", []),
            ("driver.c", "driver", []),
            ("module.c", "module.so", ["-Wno-unused-parameter", "-shared", "-fPIC"]),
        ]:
            subprocess.run([*cc, *flags, source, "-o", binary, "-lpam"], cwd=path,
                           check=True, timeout=15)
        module = path / "module.so"
        valid = b"fixture\nsample secret"
        cases = [
            (valid, "", "", 0),
            (b"fixture\nwrong", "", "", 1),
            (b"other\nsample secret", "", "", 1),
            (b"fixture\n", "", "", 1),
            (valid + b"\0extra", "", "", 1),
            (b"fixture\n" + b"x" * 513, "", "", 1),
            (valid, "rename", "", 1),
            (valid, "", "rename", 1),
            (valid, "", "expired", 1),
        ]
        for payload, auth, account, expected in cases:
            (path / "atomos-entry").write_text(
                f"auth required {module} {auth}\naccount required {module} {account}\n")
            result = subprocess.run([path / "driver"], input=payload, cwd=path, env={},
                                    capture_output=True, timeout=5)
            if result.returncode != expected or result.stdout or result.stderr:
                raise SystemExit("Unexpected PAM result or output")
        print(f"PASS {len(cases)} disposable PAM cases")


if __name__ == "__main__":
    run()
