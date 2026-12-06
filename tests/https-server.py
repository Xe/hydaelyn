#!/usr/bin/env python3
"""Serve disposable sysupdate fixtures over TLS."""
import argparse
import functools
import http.server
import ssl

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("directory")
parser.add_argument("certificate")
parser.add_argument("key")
parser.add_argument("--port", type=int, default=18443)
args = parser.parse_args()
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(args.certificate, args.key)
handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=args.directory)
server = http.server.ThreadingHTTPServer(("127.0.0.1", args.port), handler)
server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()
