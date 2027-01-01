import AdGodCore
import Foundation

struct ParsedIPv4UdpDnsPacket: Sendable {
    let srcIP: [UInt8] // 4 bytes
    let dstIP: [UInt8] // 4 bytes
    let srcPort: UInt16
    let dstPort: UInt16
    let dnsPayload: Data
    let transactionId: UInt16
    let queryFlags: UInt16
    let domain: String
    let queryType: UInt16
    let queryClass: UInt16
    let questionEndOffset: Int

    var queryTypeName: String {
        switch queryType {
        case 1: return "A"
        case 2: return "NS"
        case 5: return "CNAME"
        case 6: return "SOA"
        case 12: return "PTR"
        case 15: return "MX"
        case 16: return "TXT"
        case 28: return "AAAA"
        case 33: return "SRV"
        case 64: return "SVCB"
        case 65: return "HTTPS"
        default: return "TYPE\(queryType)"
        }
    }
}

enum DnsPacketCodec {
    /// Parses a raw IPv4/UDP:53 DNS query packet read from NEPacketTunnelFlow.
    static func parseIPv4UdpDnsQuery(packet: Data) -> ParsedIPv4UdpDnsPacket? {
        let bytes = [UInt8](packet)
        guard bytes.count >= 28 else { return nil }

        // IPv4 header
        let version = bytes[0] >> 4
        let ihl = Int(bytes[0] & 0x0F) * 4
        guard version == 4, ihl >= 20, bytes.count >= ihl + 8 else { return nil }

        // UDP protocol == 17
        guard bytes[9] == 17 else { return nil }

        let srcIP = Array(bytes[12..<16])
        let dstIP = Array(bytes[16..<20])

        // UDP header
        let srcPort = (UInt16(bytes[ihl]) << 8) | UInt16(bytes[ihl + 1])
        let dstPort = (UInt16(bytes[ihl + 2]) << 8) | UInt16(bytes[ihl + 3])
        let udpLen = Int((UInt16(bytes[ihl + 4]) << 8) | UInt16(bytes[ihl + 5]))
        guard dstPort == 53, udpLen >= 20, ihl + udpLen <= bytes.count else { return nil }

        let dnsStart = ihl + 8
        let dnsEnd = ihl + udpLen
        let dnsBytes = Array(bytes[dnsStart..<dnsEnd])
        guard dnsBytes.count >= 12 else { return nil }

        let txId = (UInt16(dnsBytes[0]) << 8) | UInt16(dnsBytes[1])
        let flags = (UInt16(dnsBytes[2]) << 8) | UInt16(dnsBytes[3])
        // Must be a query (QR bit == 0)
        guard (flags & 0x8000) == 0 else { return nil }

        let qdCount = (UInt16(dnsBytes[4]) << 8) | UInt16(dnsBytes[5])
        guard qdCount >= 1 else { return nil }

        guard let (domain, nextOffset) = parseDomainName(dnsBytes, startOffset: 12),
              nextOffset + 4 <= dnsBytes.count
        else {
            return nil
        }

        let qType = (UInt16(dnsBytes[nextOffset]) << 8) | UInt16(dnsBytes[nextOffset + 1])
        let qClass = (UInt16(dnsBytes[nextOffset + 2]) << 8) | UInt16(dnsBytes[nextOffset + 3])
        let questionEnd = nextOffset + 4

        return ParsedIPv4UdpDnsPacket(
            srcIP: srcIP,
            dstIP: dstIP,
            srcPort: srcPort,
            dstPort: dstPort,
            dnsPayload: Data(dnsBytes),
            transactionId: txId,
            queryFlags: flags,
            domain: domain,
            queryType: qType,
            queryClass: qClass,
            questionEndOffset: questionEnd
        )
    }

    /// Builds a DNS wire response for a blocked domain (`0.0.0.0` / `::` or `NXDOMAIN`).
    static func buildBlockedDnsResponse(
        for query: ParsedIPv4UdpDnsPacket,
        mode: DnsBlockingMode
    ) -> Data {
        let queryBytes = [UInt8](query.dnsPayload)
        guard query.questionEndOffset <= queryBytes.count, query.questionEndOffset >= 12 else {
            return Data()
        }

        let rdBit: UInt16 = query.queryFlags & 0x0100
        let questionSlice = queryBytes[12..<query.questionEndOffset]

        var response: [UInt8] = []
        response.reserveCapacity(query.questionEndOffset + 32)

        // Transaction ID
        response.append(UInt8(query.transactionId >> 8))
        response.append(UInt8(query.transactionId & 0xFF))

        if mode == .nxdomain {
            // QR=1 (0x8000), RA=1 (0x0080), RCODE=3 NXDOMAIN
            let respFlags: UInt16 = 0x8083 | rdBit
            response.append(UInt8(respFlags >> 8))
            response.append(UInt8(respFlags & 0xFF))
            // QDCOUNT=1, ANCOUNT=0, NSCOUNT=0, ARCOUNT=0
            response.append(contentsOf: [0, 1, 0, 0, 0, 0, 0, 0])
            response.append(contentsOf: questionSlice)
            return Data(response)
        }

        // Null-IP mode: 0.0.0.0 for A, :: for AAAA, NOERROR NODATA for other types
        let respFlags: UInt16 = 0x8080 | rdBit
        response.append(UInt8(respFlags >> 8))
        response.append(UInt8(respFlags & 0xFF))

        if query.queryType == 1 {
            // A record -> 0.0.0.0
            response.append(contentsOf: [0, 1, 0, 1, 0, 0, 0, 0])
            response.append(contentsOf: questionSlice)
            // Name pointer to offset 12 (0xC00C), TYPE A (1), CLASS IN (1), TTL 60, RDLEN 4, 0.0.0.0
            response.append(contentsOf: [
                0xC0, 0x0C,
                0x00, 0x01,
                0x00, 0x01,
                0x00, 0x00, 0x00, 0x3C,
                0x00, 0x04,
                0x00, 0x00, 0x00, 0x00,
            ])
        } else if query.queryType == 28 {
            // AAAA record -> ::
            response.append(contentsOf: [0, 1, 0, 1, 0, 0, 0, 0])
            response.append(contentsOf: questionSlice)
            response.append(contentsOf: [
                0xC0, 0x0C,
                0x00, 0x1C,
                0x00, 0x01,
                0x00, 0x00, 0x00, 0x3C,
                0x00, 0x10,
                0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ])
        } else {
            // NOERROR empty answer for HTTPS / SVCB / TXT / etc.
            response.append(contentsOf: [0, 1, 0, 0, 0, 0, 0, 0])
            response.append(contentsOf: questionSlice)
        }

        return Data(response)
    }

    /// Wraps a DNS wire response inside a complete IPv4 + UDP packet addressed back to the original requester.
    static func wrapIPv4UdpResponse(
        original: ParsedIPv4UdpDnsPacket,
        dnsResponsePayload: Data
    ) -> Data? {
        let udpLength = 8 + dnsResponsePayload.count
        let totalLength = 20 + udpLength
        guard totalLength <= 65535, original.srcIP.count == 4, original.dstIP.count == 4 else {
            return nil
        }

        // Swapped endpoints: server (original dstIP:dstPort) -> client (original srcIP:srcPort)
        let respSrcIP = original.dstIP
        let respDstIP = original.srcIP
        let respSrcPort = original.dstPort
        let respDstPort = original.srcPort

        var ipv4: [UInt8] = [
            0x45, // Version 4, IHL 5 (20 bytes)
            0x00, // DSCP / ECN
            UInt8((totalLength >> 8) & 0xFF),
            UInt8(totalLength & 0xFF),
            0x00, 0x00, // Identification
            0x40, 0x00, // Don't Fragment
            0x40, // TTL = 64
            0x11, // Protocol = UDP (17)
            0x00, 0x00, // Checksum placeholder
            respSrcIP[0], respSrcIP[1], respSrcIP[2], respSrcIP[3],
            respDstIP[0], respDstIP[1], respDstIP[2], respDstIP[3],
        ]

        let ipChecksum = computeOnesComplementChecksum(ipv4)
        ipv4[10] = UInt8((ipChecksum >> 8) & 0xFF)
        ipv4[11] = UInt8(ipChecksum & 0xFF)

        var udp: [UInt8] = [
            UInt8((respSrcPort >> 8) & 0xFF),
            UInt8(respSrcPort & 0xFF),
            UInt8((respDstPort >> 8) & 0xFF),
            UInt8(respDstPort & 0xFF),
            UInt8((udpLength >> 8) & 0xFF),
            UInt8(udpLength & 0xFF),
            0x00, 0x00, // UDP checksum placeholder
        ]

        let payloadBytes = [UInt8](dnsResponsePayload)
        let udpChecksum = computeUdpChecksum(
            srcIP: respSrcIP,
            dstIP: respDstIP,
            udpHeader: udp,
            payload: payloadBytes
        )
        udp[6] = UInt8((udpChecksum >> 8) & 0xFF)
        udp[7] = UInt8(udpChecksum & 0xFF)

        var packet = Data()
        packet.reserveCapacity(totalLength)
        packet.append(contentsOf: ipv4)
        packet.append(contentsOf: udp)
        packet.append(contentsOf: payloadBytes)
        return packet
    }

    // MARK: - Helpers

    private static func parseDomainName(_ bytes: [UInt8], startOffset: Int) -> (String, Int)? {
        var labels: [String] = []
        var offset = startOffset
        var endOffset = startOffset
        var jumped = false
        var guardCounter = 0

        while offset < bytes.count {
            guardCounter += 1
            if guardCounter > 128 { return nil }

            let len = Int(bytes[offset])
            if len == 0 {
                if !jumped {
                    endOffset = offset + 1
                }
                break
            }
            if (len & 0xC0) == 0xC0 {
                // Compression pointer
                guard offset + 1 < bytes.count else { return nil }
                let pointer = ((len & 0x3F) << 8) | Int(bytes[offset + 1])
                guard pointer < bytes.count else { return nil }
                if !jumped {
                    endOffset = offset + 2
                    jumped = true
                }
                offset = pointer
                continue
            }
            guard len <= 63, offset + 1 + len <= bytes.count else { return nil }
            let slice = bytes[(offset + 1)..<(offset + 1 + len)]
            guard let label = String(bytes: slice, encoding: .ascii) else { return nil }
            labels.append(label.lowercased())
            offset += 1 + len
            if !jumped {
                endOffset = offset
            }
        }

        return (labels.joined(separator: "."), endOffset)
    }

    private static func computeOnesComplementChecksum(_ bytes: [UInt8]) -> UInt16 {
        var sum: UInt32 = 0
        var i = 0
        while i + 1 < bytes.count {
            sum += (UInt32(bytes[i]) << 8) | UInt32(bytes[i + 1])
            i += 2
        }
        if i < bytes.count {
            sum += UInt32(bytes[i]) << 8
        }
        while (sum >> 16) != 0 {
            sum = (sum & 0xFFFF) + (sum >> 16)
        }
        return ~UInt16(sum & 0xFFFF)
    }

    private static func computeUdpChecksum(
        srcIP: [UInt8],
        dstIP: [UInt8],
        udpHeader: [UInt8],
        payload: [UInt8]
    ) -> UInt16 {
        let udpLen = udpHeader.count + payload.count
        var pseudo: [UInt8] = []
        pseudo.reserveCapacity(12 + udpLen)
        pseudo.append(contentsOf: srcIP)
        pseudo.append(contentsOf: dstIP)
        pseudo.append(0x00)
        pseudo.append(0x11) // UDP
        pseudo.append(UInt8((udpLen >> 8) & 0xFF))
        pseudo.append(UInt8(udpLen & 0xFF))
        pseudo.append(contentsOf: udpHeader)
        pseudo.append(contentsOf: payload)

        let raw = computeOnesComplementChecksum(pseudo)
        return raw == 0 ? 0xFFFF : raw
    }
}
