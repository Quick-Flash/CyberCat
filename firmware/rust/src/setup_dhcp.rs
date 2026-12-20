use embassy_time::Timer;
use esp_println::println;

pub async fn dhcp_server(stack: embassy_net::Stack<'static>) {
    use embassy_net::{
        IpAddress, IpEndpoint, Ipv4Address,
        udp::{PacketMetadata, UdpSocket},
    };
    const PACKET_SIZE: usize = 576;
    let mut rx_meta = [PacketMetadata::EMPTY; 2];
    let mut tx_meta = [PacketMetadata::EMPTY; 2];
    let mut rx = [0; PACKET_SIZE];
    let mut tx = [0; PACKET_SIZE];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx, &mut tx_meta, &mut tx);
    if socket.bind(67).is_err() {
        println!("[wifi] setup DHCP bind failed");
        loop {
            Timer::after_secs(60).await;
        }
    }
    let mut request = [0; PACKET_SIZE];
    let mut response = [0; PACKET_SIZE];
    loop {
        let Ok((len, _)) = socket.recv_from(&mut request).await else {
            continue;
        };
        if len < 240
            || request[0] != 1
            || request[1] != 1
            || request[2] < 6
            || request[236..240] != [99, 130, 83, 99]
        {
            continue;
        }
        let mut message_type = 0;
        let mut at = 240;
        while at < len {
            let option = request[at];
            at += 1;
            if option == 255 {
                break;
            }
            if option == 0 || at >= len {
                continue;
            }
            let size = request[at] as usize;
            at += 1;
            if at + size > len {
                break;
            }
            if option == 53 && size == 1 {
                message_type = request[at];
            }
            at += size;
        }
        if message_type != 1 && message_type != 3 {
            continue;
        }
        response[..240].copy_from_slice(&request[..240]);
        response[0] = 2;
        response[16..20].copy_from_slice(&[192, 168, 4, 2]);
        response[20..24].copy_from_slice(&[192, 168, 4, 1]);
        response[236..240].copy_from_slice(&[99, 130, 83, 99]);
        let options = &mut response[240..];
        let mut n = 0;
        let reply_type = if message_type == 1 { 2 } else { 5 };
        options[n..n + 3].copy_from_slice(&[53, 1, reply_type]);
        n += 3;
        options[n..n + 6].copy_from_slice(&[54, 4, 192, 168, 4, 1]);
        n += 6;
        options[n..n + 6].copy_from_slice(&[51, 4, 0, 0, 14, 16]);
        n += 6;
        options[n..n + 6].copy_from_slice(&[1, 4, 255, 255, 255, 0]);
        n += 6;
        options[n..n + 6].copy_from_slice(&[3, 4, 192, 168, 4, 1]);
        n += 6;
        options[n..n + 6].copy_from_slice(&[6, 4, 192, 168, 4, 1]);
        n += 6;
        options[n] = 255;
        let endpoint = IpEndpoint::new(IpAddress::Ipv4(Ipv4Address::BROADCAST), 68);
        let result = socket.send_to(&response[..241 + n], endpoint).await;
        println!("[wifi] setup DHCP {reply_type}: {result:?}");
    }
}
