#!/usr/bin/env python3
"""A tiny MQTT 3.1.1 broker over TLS for the probe: it acknowledges and delivers nothing."""
import socketserver
import ssl
import sys

CONNECT, PUBLISH, SUBSCRIBE, PINGREQ, DISCONNECT = 1, 3, 8, 12, 14


class Session(socketserver.StreamRequestHandler):
    def packet(self):
        head = self.rfile.read(1)
        if not head:
            return None, 0, b""
        length = shift = 0
        while True:
            byte = self.rfile.read(1)[0]
            length |= (byte & 127) << shift
            shift += 7
            if byte < 128:
                break
        return head[0] >> 4, head[0] & 15, self.rfile.read(length)

    def handle(self):
        published = 0
        print("tls", *self.request.cipher()[:2], flush=True)
        while True:
            kind, flags, body = self.packet()
            if kind == CONNECT:
                self.wfile.write(b"\x20\x02\x00\x00")
            elif kind == PUBLISH:
                published += 1
                if flags & 6:
                    at = 2 + int.from_bytes(body[:2], "big")
                    self.wfile.write(b"\x40\x02" + body[at : at + 2])
            elif kind == SUBSCRIBE:
                self.wfile.write(b"\x90\x03" + body[:2] + b"\x00")
            elif kind == PINGREQ:
                self.wfile.write(b"\xd0\x00")
            elif kind in (None, DISCONNECT):
                break
        print("published", published, flush=True)


class Broker(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True

    def get_request(self):
        raw, address = super().get_request()
        raw.settimeout(120)
        return self.tls.wrap_socket(raw, server_side=True), address


with Broker(("0.0.0.0", int(sys.argv[3])), Session) as broker:
    broker.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    broker.tls.load_cert_chain(sys.argv[1], sys.argv[2])
    print("listening", sys.argv[3], flush=True)
    broker.serve_forever()
