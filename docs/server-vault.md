# Optional server vault unlock

The default remains manual entry. A signed-in owner can optionally use an encrypted server credential for a workspace chat or a planning review. A Linux administrator and a compromised running account service could use that credential. Keep manual entry on shared or untrusted hosts. A stronger disk boundary does not protect a running compromised host.

## Before enrollment

- Keep a separate recovery copy of the original passphrase. Do not change the vault, usage history or prior holds. Hardware replacement or firmware changes can make a sealed credential unusable.
- Give the HTTPS entry and account service different dedicated unprivileged identities, both separate from jobs and repository code. The supervisor must own the listener. Expose it as `/run/atomos-entry/workspace.sock` in the broker namespace, with a root-owned parent that only root can modify. Use mode 0600 and the dedicated HTTPS identity as socket owner. The web bridge must see this same socket as `workspace.sock` in its private IPC directory. Never give another process that identity or access to the socket. This socket is the login trust boundary.
- Use a private mount namespace, no core dumps, no request logging, protected process metadata and no access to the credential directory from other services. Keep the catalog and provider client separated. Verify with a disposable account that ordinary logins, jobs, other services and the isolated planner cannot read the credential or open the broker socket. A socket name and file mode alone cannot prove isolation.
- Require working TPM2 support and [systemd encrypted credentials](https://man7.org/linux/man-pages/man1/systemd-creds.1.html). Check `systemd-analyze has-tpm2`. Do not use automatic key selection or weaken the policy on a machine without full support.

## Installation and recovery

An administrator must seal the passphrase locally with `systemd-creds encrypt --with-key=host+tpm2 --name=atomos-vault` using private input on stdin with no trailing newline. Store the encrypted output outside all repositories and backups of project data, in a root-only directory. Never use command arguments, environment variables, browser storage, shell history or temporary plaintext files for the passphrase. Test this procedure first with a disposable value. Do not print decrypted output.

Only on the private account service, add `LoadCredentialEncrypted=atomos-vault:/etc/credstore.encrypted/atomos-vault`. Use a simple service name with the default system credential directory. Append `--server-vault` after `--workspace` and optional `--planning`. The service manager makes plaintext available to that service while it runs. A status query can start the service. The account worker reads the credential only for an explicit review. Do not reuse a workspace process for unrelated commands.

A credential may be owner-read-only or root-owned with exactly one named service reader on a read-only mount. The latter requires Linux and system Python 3. The broker checks the access list on the open file. A group-readable mode alone is insufficient. Reject extra readers, write permissions and missing access checks. Test this with a disposable encrypted credential before enrollment.

After sign-in, chat and planning check the account service before showing the form. **Use the vault saved on this server** is selected automatically when configured. Uncheck it for manual entry. Only the read-only availability check can repeat once during startup. If it fails, cancel and reopen the review. Reviews, approvals and sends never retry. Review expiry, usage checks and final approval still apply. No secret is returned to the page. Cancel before approval to leave the request unsent. Check history before any further action after an uncertain delivery.

To disable or recover, close sessions, reconcile pending requests, stop the private account service, remove both the flag and credential directive, reload the units and verify manual access with the original passphrase. A credential decryption failure can prevent the unit from starting, so removing the directive matters. Retire the sealed file separately after verifying recovery. Never roll back the usage journal. Re-enroll only through a new owner decision.
