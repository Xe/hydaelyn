"""Fleet input constraints shared by the builder and GitHub importer."""

import re
import subprocess

NAME = re.compile(r"[a-z][a-z0-9_-]{0,30}")
KEY = re.compile(r"(?:ssh-ed25519|ssh-rsa|ecdsa-sha2-nistp(?:256|384|521)|sk-ssh-ed25519@openssh\.com|sk-ecdsa-sha2-nistp256@openssh\.com) [A-Za-z0-9+/]+=*(?: [^\r\n]*)?")
ADMIN_GROUP = "hydaelyn-admin"
ADMIN_GID = 59999
MIN_UID = 20000


def validate_ssh_keys(name, keys):
    if not isinstance(keys, list) or not keys or not all(KEY.fullmatch(key) for key in keys):
        raise ValueError(f"Invalid SSH public key for {name}")
    for key in keys:
        subprocess.run(
            ["ssh-keygen", "-l", "-f", "/dev/stdin"],
            input=key + "\n", text=True, stdout=subprocess.DEVNULL, check=True,
        )
