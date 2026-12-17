/* Linux-PAM adapter for one password and one specific account. */
#include <security/pam_appl.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

struct secret {
    const char *password;
    bool used;
    bool rejected;
};

static int answer(int count, const struct pam_message **msg,
                  struct pam_response **out, void *data) {
    struct secret *s = data;
    if (count != 1 || !msg || !msg[0] || !out || s->used ||
        msg[0]->msg_style != PAM_PROMPT_ECHO_OFF) {
        s->rejected = true;
        return PAM_CONV_ERR;
    }
    s->used = true;
    struct pam_response *reply = calloc(1, sizeof(*reply));
    if (!reply) return PAM_BUF_ERR;
    reply->resp = strdup(s->password);
    if (!reply->resp) {
        free(reply);
        return PAM_BUF_ERR;
    }
    *out = reply; /* PAM takes ownership. */
    return PAM_SUCCESS;
}

static bool same_user(pam_handle_t *handle, const char *owner) {
    const void *user = NULL;
    return pam_get_item(handle, PAM_USER, &user) == PAM_SUCCESS &&
           user && strcmp(user, owner) == 0;
}

static bool verify(const char *owner, const char *directory, const char *password) {
    pam_handle_t *handle = NULL;
    struct secret secret = {.password = password};
    const struct pam_conv conv = {answer, &secret};
    int rc = pam_start_confdir("atomos-entry", owner, &conv, directory, &handle);
    if (rc != PAM_SUCCESS) return false;
    const int flags = PAM_SILENT | PAM_DISALLOW_NULL_AUTHTOK;
    rc = pam_authenticate(handle, flags);
    if (rc == PAM_SUCCESS && secret.used && !secret.rejected && same_user(handle, owner))
        rc = pam_acct_mgmt(handle, flags);
    else
        rc = PAM_AUTH_ERR;
    bool allowed = rc == PAM_SUCCESS && !secret.rejected && same_user(handle, owner);
    return pam_end(handle, rc) == PAM_SUCCESS && allowed;
}

/* One bounded pipe record. EOF terminates the password, including any newline. */
static int check_input(const char *owner, const char *directory) {
    char record[64 + 1 + 512 + 1] = {0};
    size_t used = 0;
    int result = EXIT_FAILURE;
    while (used < sizeof record) {
        ssize_t n = read(STDIN_FILENO, record + used, sizeof record - used);
        if (n < 0) goto done;
        if (n == 0) break;
        used += (size_t)n;
    }
    size_t len = strlen(owner);
    if (len > 0 && len <= 64 && used > len + 1 && used <= len + 1 + 512 &&
        !memchr(record, 0, used) && !memcmp(record, owner, len) && record[len] == '\n' &&
        verify(owner, directory, record + len + 1))
        result = EXIT_SUCCESS;
done:
    explicit_bzero(record, sizeof record);
    return result;
}
