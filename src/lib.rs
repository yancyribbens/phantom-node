use std::{panic, thread};
use std::io::{BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{SystemTime, UNIX_EPOCH};
use std::thread::JoinHandle;

use bitcoin::{BlockHash, Network};
use bitcoin::pow::{CompactTarget}; 
use bitcoin::blockdata::block::{Block, Header, TxMerkleNode, Version}; 
use bitcoin::consensus::{encode, Decodable};
use bitcoin::secp256k1::rand::Rng;
use bitcoin::p2p::message::{NetworkMessage, RawNetworkMessage};
use bitcoin::p2p::{self, address, message_network};

use bitcoin::hashes::Hash;

use bitcoin::p2p::message_blockdata::Inventory;

const GENESIS_BLOCKHASH: &str = "00000008819873e925422c1ff0f99f7cc9bbb232af63a077a480a3633bee1ef6";

const INVALID_CB_NO_BAN_VERSION: u32 = 70015;
const WTXID_RELAY_VERSION: u32 = 70016;

/// TODO rename function _handler instead of _listener

fn build_version_message(address: SocketAddr, protocol_version: u32) -> NetworkMessage {
    let my_address = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0);
    let services = p2p::ServiceFlags::NETWORK;
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).expect("Time error").as_secs();
    let addr_recv = address::Address::new(&address, p2p::ServiceFlags::NONE);
    let addr_from = address::Address::new(&my_address, p2p::ServiceFlags::NONE);
    let nonce: u64 = bitcoin::secp256k1::rand::thread_rng().r#gen();
    let user_agent = String::from("phantom-node");
    let start_height: i32 = 0;

    bitcoin::p2p::message::NetworkMessage::Version(message_network::VersionMessage {
        version: protocol_version,
        services,
        timestamp: timestamp as i64,
        receiver: addr_recv,
        sender: addr_from,
        nonce,
        user_agent,
        start_height,
        relay: false,
    })
}

fn read_version_msg(read_stream: TcpStream) {
    // handle headers request. 
    let mut stream_reader = BufReader::new(read_stream);
    let msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();

    match msg.payload() {
        NetworkMessage::Version(_) => {},
        _ => panic!("expected version message"),
    }
}

/// TOOO add doc comments
pub fn ping_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // send ping 
            let nonce: u64 = bitcoin::secp256k1::rand::thread_rng().r#gen();
            let ping = NetworkMessage::Ping(nonce);
            let ping_msg = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                ping,
            );
            let _ = socket.write_all(encode::serialize(&ping_msg).as_slice());

            // read reply (should disconnect since no handshake proceeded). 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader);

            if net_msg.is_ok() {
                panic!("epected error when there was none");
            }
        } else {
            println!("error starting socket listener");
        }

    });

    (socket, handle)
}

/// TOOO add doc comments
pub fn verack_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // send verack
            let verack = NetworkMessage::Verack;
            let verack_msg = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                verack,
            );
            let _ = socket.write_all(encode::serialize(&verack_msg).as_slice());

            // read reply (should disconnect since no handshake proceeded). 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader);

            if net_msg.is_ok() {
                panic!("epected error when there was none");
            }
        } else {
            println!("error starting socket listener");
        }

    });

    (socket, handle)
}

/// TOOO add doc comments
pub fn header_request_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // send header request 
            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            let header = Header {
                version: Version::TWO,
                prev_blockhash: genesis_block_hash,
                merkle_root: TxMerkleNode::all_zeros(),
                time: 0,
                bits: CompactTarget::default(),
                nonce: 0,
            };
            let header_msg = NetworkMessage::Headers(vec![header]);
            let raw_header_msg = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                header_msg,
            );
            let _ = socket.write_all(encode::serialize(&raw_header_msg).as_slice());

            // read reply (should disconnect since no handshake proceeded). 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader);

            if net_msg.is_ok() {
                panic!("epected error when there was none");
            }
        } else {
            println!("error starting socket listener");
        }

    });

    (socket, handle)
}

/// TODO add doc comments
pub fn block_request_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // send header request 
            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            let header = Header {
                version: Version::TWO,
                prev_blockhash: genesis_block_hash,
                merkle_root: TxMerkleNode::all_zeros(),
                time: 0,
                bits: CompactTarget::default(),
                nonce: 0,
            };

            // send block request 
            let block = Block {
                header,
                txdata: vec![]
            };
            let block_msg = NetworkMessage::Block(block);
            let raw_block_msg = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                block_msg
            );

            let _ = socket.write_all(encode::serialize(&raw_block_msg).as_slice());

            // read reply (should disconnect since no handshake proceeded). 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader);

            if net_msg.is_ok() {
                panic!("epected error when there was none");
            }
        }
    });

    (socket, handle)
}

/// TODO add doc comments
pub fn inv_request_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // send inv request 
            let hash = Hash::all_zeros();
            let inv = Inventory::Block(hash); 
            let inv_msg = NetworkMessage::Inv(vec![inv]);
            let raw_inv_msg = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                inv_msg
            );

            let _ = socket.write_all(encode::serialize(&raw_inv_msg).as_slice());

            // read reply (should disconnect since no handshake proceeded). 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader);

            if net_msg.is_ok() {
                panic!("epected error when there was none");
            }
        }
    });

    (socket, handle)
}

/// TODO add doc comments
pub fn version_message_listener() -> (SocketAddr, JoinHandle<()>) {
    // * -> node spins up beginning with version message.
    // * <- phantom node reads version message (assert version rcvd).

    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());
        };
    });

    (socket, handle)
}

/// Listen for a P2P handshake using protocol version 70015.
///
/// node spins up beginning with version message 70015. ->
///     * phantom node reads version message (assert version).
///     <- phantom node sends version message of its own.
/// node reads phantom's version message 70015. *
/// node responds with a verack. ->
///     * phantom node reads verack (assert verack rcvd).
///     <- phantom node finish's handshake with it's own verack message. 
pub fn handshake_listener() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // write handshake respone
            let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
            let version_message = build_version_message(address, INVALID_CB_NO_BAN_VERSION);
            let network = Network::Signet;
            let hand_shake_response = RawNetworkMessage::new(network.magic(), version_message);
            let _ = socket.write_all(encode::serialize(&hand_shake_response).as_slice());

            // read client verack 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();

            match net_msg.payload() {
                NetworkMessage::Verack => {},
                _ => panic!("expected verack message"),
            }

            // reply to client with verack completing handshake.
            let verack = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                NetworkMessage::Verack,
            );
            let _ = socket.write_all(encode::serialize(&verack).as_slice());
        }
    });

    (socket, handle)
}

/// TODO finish implentation
///
/// Currently this will finish the handshake where it recieves the client verack
/// sending it's own verack.
///
/// The connecting host sends it's last hash.  For IBD this is the genesis block
/// that is sent via GetHeaders
/// 
/// 1) assert next message is GetHeaders and that the headers contains the genesis blockhash
/// 2) send response of the secound hash header.
/// 3) assert host sends GetData requesting the secound block.
/// 4) send a block which is block 1 (next block after block 0 genesis block).
/// 5) handle next GetHeaders request and assert it contains block 1
/// 6) retrun empty result, this should inform the client it's up to date
///
/// TODO add doc comments
// expected workflow:
// --- handshake ---
// 1) Send a version message to host
//    // TODO the height should be sent instead of always zero.
// 2) Handle response from version message
// 3) Send Verack in respons to version message
// 4) Handle Verack message from host
//  --- ibd ---
// 5) Lookup the last hash received with HashTracker and send that to host
//    // TODO the locator should be a list of hashes.  Currently only sending
//    the first hash is fine when starting from zero, but, if a fork happend
//    this causes the host to start transmitting again from the beginning.
// 6) Send GetHeadersMessage with last hash (for IBD this will be the genesis block)
// 7) Handle the Headers respons from host.  If the headers response is empty then we are up to
//    date.  If it is not, then push headers into queue
// 8) Send GetData with the list of headers from (7) which will be in 2k size chunks
// 9) Handle the reply from GetData which is a Block corresponding to each hash header sent in (8)
//    Remove the header from the queue created in (7) until there is none left, then send a
//    getheader with the last one recieved
//  10) repeat step (7) - Handle Headers adding them to queue
//  11) repeat step (8) - Send GetData
//  12) repeat until the reply to GetHeadersMessage is empty set meaning sync is complete.
pub fn ibd_handler() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // write handshake respone
            let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
            let version_message = build_version_message(address, INVALID_CB_NO_BAN_VERSION);
            let network = Network::Signet;
            let hand_shake_response = RawNetworkMessage::new(network.magic(), version_message);
            let _ = socket.write_all(encode::serialize(&hand_shake_response).as_slice());

            // read client verack 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);

            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();
            match net_msg.payload() {
                NetworkMessage::Verack => {},
                _ => panic!("expected verack message"),
            }

            // reply to client with verack completing handshake.
            let verack = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                NetworkMessage::Verack,
            );
            let _ = socket.write_all(encode::serialize(&verack).as_slice());

            //match net_msg.payload() {
                //NetworkMessage::Pong(_) => {},
                //_ => panic!("expected pong"),
            //}
        }
    });

    (socket, handle)
}


/// Listen for a P2P handshake using protocol version 70016.

/// node spins up sending version message 70016. ->
///     * phantom node reads version message (assert version).
///     <- phantom node sends version message of its own.
/// node reads phantom's version message 70016. *
/// node sends WtxidRelay message. ->
///     phantom node reads WtxidRelay (assert). *
/// node sends SendAddrV2, ->
///     phantom node reads SendAddrV2 (assert). *
///     phantom node sends Verack. ->
/// node reads verack *
/// node sends it's own verack ->
///     * phanom node reads verack (assert)
pub fn handshake_wtxid_listener() -> (SocketAddr, JoinHandle<()>) {
    // Bind to port 0 for a random available port
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        if let Ok((mut socket, _)) = listener.accept() {
            read_version_msg(socket.try_clone().unwrap());

            // write handshake respone
            let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
            let version_message = build_version_message(address, WTXID_RELAY_VERSION);
            let network = Network::Signet;
            let hand_shake_response = RawNetworkMessage::new(network.magic(), version_message);
            let _ = socket.write_all(encode::serialize(&hand_shake_response).as_slice());

            // read client wtxid 
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();
            match net_msg.payload() {
                NetworkMessage::WtxidRelay => {},
                _ => panic!("expected WtxidRelay msg"),
            }

            // read client send addr v2
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();
            match net_msg.payload() {
                NetworkMessage::SendAddrV2=> {},
                _ => panic!("expected SendAddrV2 msg"),
            }

             //reply to client with verack completing handshake.
            let verack = RawNetworkMessage::new(
                bitcoin::Network::Signet.magic(),
                NetworkMessage::Verack,
            );
            let _ = socket.write_all(encode::serialize(&verack).as_slice());

            // read client verack
            let read_stream = socket.try_clone().unwrap();
            let mut stream_reader = BufReader::new(read_stream);
            let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();
            match net_msg.payload() {
                NetworkMessage::Verack => {},
                _ => panic!("expected Verck msg"),
            }
        }
    });

    (socket, handle)
}

#[cfg(test)]
mod tests {}
