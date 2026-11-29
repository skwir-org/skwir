#!/bin/sh
# In a root entered as its root user in a user namespace of one user
# (tools/package/try.sh), rpm cannot give a file to another user or group
# (polkit's to `polkitd`, which GVfs brings through udisks2, ADR-041
# amended): dnf runs under fakeroot there, which keeps such owners in
# memory only, as dpkg does in Debian's and Ubuntu's roots
# (rootless-apt.sh).
#
#     tools/package/linux/rootless-dnf.sh     # as the root's root, once
set -eu
if ! command -v fakeroot-sysv >/dev/null; then
    dnf -y -q install fakeroot >/dev/null
fi
cat > /usr/local/sbin/dnf <<'SCRIPT'
#!/bin/sh
FAKEROOTDONTTRYCHOWN=1 exec fakeroot-sysv /usr/bin/dnf "$@"
SCRIPT
chmod +x /usr/local/sbin/dnf
