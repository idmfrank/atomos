#!/bin/bash
# Run in the private, owner-provisioned client directory. No caller-selected
# host, remote command, request body or fallback. Keep wire data out of chat.
set -uo pipefail
umask 077
export PATH=/usr/bin:/bin
unavailable() { printf '%s\n' '{"source":"unavailable"}'; exit 1; }
review() { printf '%s\n' '{"source":"review_required"}'; exit 1; }
[[ $# == 0 && $(stat -c '%u:%a' .) == "$UID:700" && $UID != 0 ]] || review
for file in ssh_config known_hosts pin.json; do
    [[ -f $file && ! -L $file && $(stat -c '%u:%a:%h' "$file") == "$UID:600:1" ]] || review
done
[[ -x ./atomos-project ]] || review

# Hold the verifier open across exactly one authenticated SSH process.
coproc CHECK { read -r ready || exit 1; exec ./atomos-project --verify-open 2>/dev/null; }
pid=$CHECK_PID
exec 3<&"${CHECK[0]}" 4>&"${CHECK[1]}"
writer=${CHECK[1]}
exec {writer}>&-
printf '\n' >&4
IFS= read -r challenge <&3 || review
[[ $challenge == '{"pin":'* ]] || review
# Forward at most one extra byte to the verifier. The SSH exit status is
# independently required before releasing even a correctly signed index.
printf '%s\n' "$challenge" |
    timeout -k 1s 5s ssh -T -F ./ssh_config -o BatchMode=yes -o ConnectionAttempts=1 \
        -o StrictHostKeyChecking=yes -o HostKeyAlias=atomos-instance \
        -o UserKnownHostsFile=./known_hosts -o GlobalKnownHostsFile=/dev/null \
        -o UpdateHostKeys=no -o VerifyHostKeyDNS=no -o CheckHostIP=no \
        -o ControlPath=none -o ClearAllForwardings=yes -o ForwardAgent=no \
        -o ForwardX11=no -o PermitLocalCommand=no atomos-instance 2>/dev/null |
    head -c 4097 >&4
status=("${PIPESTATUS[@]}")
exec 4>&-
IFS= read -r result <&3 || unavailable
wait "$pid"
verified=$?
case ${status[1]} in
    0) ;;
    1) review ;; # remote project refusal
    *) unavailable ;;
esac
[[ $verified == 0 && ${status[0]} == 0 && ${status[2]} == 0 ]] || {
    [[ $result == '{"source":"unavailable"}' ]] && unavailable
    review
}
printf '%s\n' "$result"
