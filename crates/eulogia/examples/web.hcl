image = "docker.io/library/busybox:1.37"
command = ["sh", "-c", "cd /www && echo hello > index.html && exec httpd -f -p 8080"]
ports = [{ host = 8080, guest = 8080 }]
volumes = { site = "/www" }
