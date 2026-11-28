from collections import deque
from pathlib import Path
import socket
import struct
import time

HEADER = struct.Struct("<HHH")
REPLY = struct.Struct("<HB")
CONTROLLER = struct.Struct("<HBB")
INDEX_NONE = 0xFFFF
READ_INFO = 0x0004
READ_EXT_INDEX_LIST = 0x003C
SET_PUBLIC_ADDRESS = 0x0039
COMMAND_COMPLETE = 0x0001
COMMAND_STATUS = 0x0002
EXT_INDEX_ADDED = 0x0020
CONFIGURED = 0
UNCONFIGURED = 1
UART = 3
TABLET_UART = "998000.serial"


class Management:
    def __init__(self, connection, deadline):
        self.connection = connection
        self.deadline = deadline
        self.arrivals = deque()

    def receive(self):
        remaining = self.deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("Bluetooth controller did not become ready")
        self.connection.settimeout(remaining)
        data = self.connection.recv(65541)
        if len(data) < HEADER.size:
            raise ValueError("truncated Bluetooth management header")
        event, index, length = HEADER.unpack_from(data)
        payload = data[HEADER.size:]
        if len(payload) != length:
            raise ValueError("truncated Bluetooth management payload")
        return event, index, payload

    def command(self, opcode, index, payload=b""):
        packet = HEADER.pack(opcode, index, len(payload)) + payload
        if self.connection.send(packet) != len(packet):
            raise OSError("incomplete Bluetooth management request")

        while True:
            event, event_index, payload = self.receive()
            if event == EXT_INDEX_ADDED:
                if len(payload) != 2:
                    raise ValueError("invalid Bluetooth controller event")
                self.arrivals.append((event_index, *payload))
            if event not in (COMMAND_COMPLETE, COMMAND_STATUS) or event_index != index:
                continue
            if len(payload) < REPLY.size:
                raise ValueError("truncated Bluetooth management response")
            replied_opcode, status = REPLY.unpack_from(payload)
            if replied_opcode != opcode:
                continue
            if status:
                raise OSError(f"Bluetooth command {opcode:#06x} failed with status {status:#04x}")
            return payload[REPLY.size:]

    def controller(self):
        data = self.command(READ_EXT_INDEX_LIST, INDEX_NONE)
        if len(data) < 2 or len(data) != 2 + int.from_bytes(data[:2], "little") * CONTROLLER.size:
            raise ValueError("invalid Bluetooth controller list")
        self.arrivals.extend(CONTROLLER.iter_unpack(data[2:]))

        while True:
            while self.arrivals:
                index, kind, bus = self.arrivals.popleft()
                device = Path(f"/sys/class/bluetooth/hci{index}")
                if (
                    kind in (CONFIGURED, UNCONFIGURED)
                    and bus == UART
                    and device.exists()
                    and TABLET_UART in device.resolve().parts
                ):
                    return index, kind
            event, index, payload = self.receive()
            if event == EXT_INDEX_ADDED:
                if len(payload) != 2:
                    raise ValueError("invalid Bluetooth controller event")
                self.arrivals.append((index, *payload))


def set_address(address):
    with socket.socket(socket.AF_BLUETOOTH, socket.SOCK_RAW, socket.BTPROTO_HCI) as connection:
        connection.bind((INDEX_NONE, 3))
        management = Management(connection, time.monotonic() + 20)
        index, kind = management.controller()
        if kind == CONFIGURED:
            info = management.command(READ_INFO, index)
            if len(info) < 6:
                raise ValueError("truncated Bluetooth controller information")
            if info[:6] == address:
                return
        management.command(SET_PUBLIC_ADDRESS, index, address)
