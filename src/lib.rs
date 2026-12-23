use std::{panic, thread};
use std::io::{BufReader, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{SystemTime, UNIX_EPOCH};
use std::thread::JoinHandle;

use bitcoin::{Block, BlockHash, Network};
use bitcoin::hashes::Hash;
use bitcoin::pow::CompactTarget; 
use bitcoin::blockdata::block::{Header, TxMerkleNode, Version}; 
use bitcoin::consensus::{encode, Decodable};
use bitcoin::secp256k1::rand::Rng;
use bitcoin::p2p::{self, address, message_network};
use bitcoin::p2p::message::{NetworkMessage, RawNetworkMessage};
use bitcoin::p2p::message_blockdata::{BlockLocator, GetHeadersMessage, Inventory};

use bitcoin::hashes::sha256d;

const GENESIS_BLOCKHASH: &str = "00000008819873e925422c1ff0f99f7cc9bbb232af63a077a480a3633bee1ef6";

const INVALID_CB_NO_BAN_VERSION: u32 = 70015;
const WTXID_RELAY_VERSION: u32 = 70016;

fn hash(array: [u8; 32]) -> sha256d::Hash { sha256d::Hash::from_byte_array(array) }

fn create_block_hash(height: u32) -> BlockHash {
    BlockHash::from_byte_array(hash([height as u8; 32]).to_byte_array())
}

fn assert_response_error(read_stream: &TcpStream) {
    // read reply (should disconnect since no handshake proceeded). 
    let mut stream_reader = BufReader::new(read_stream);
    let msg = RawNetworkMessage::consensus_decode(&mut stream_reader);
    assert!(msg.is_err());
}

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

fn read_addr_v2(read_stream: TcpStream) {
    let mut stream_reader = BufReader::new(read_stream);
    let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();
    match net_msg.payload() {
        NetworkMessage::SendAddrV2=> {},
        _ => panic!("expected SendAddrV2 msg"),
    }
}

fn read_get_data(read_stream: TcpStream) {
    let mut stream_reader = BufReader::new(read_stream);
    let msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();

    let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
    let header = Header {
        version: Version::TWO,
        prev_blockhash: genesis_block_hash,
        merkle_root: TxMerkleNode::all_zeros(),
        time: 0,
        bits: CompactTarget::default(),
        nonce: 0,
    };
    let headers = vec![header];

    let hashes: Vec<BlockHash> =
        headers.iter().map(|h| h.block_hash()).collect();
    // TODO validate GetData(msg)
    let _expected_msg: Vec<Inventory> =
        hashes.iter().map(|h| Inventory::Block(*h)).collect();

    // TODO validate GetData(msg)
    match msg.payload() {
        NetworkMessage::GetData(_) => {}, // assert_eq!(msg, &expected_msg) },
        _ => panic!("expected get data message"),
    }
}

fn read_headers(read_stream: TcpStream, locator_hash: &[BlockHash]) {
    let mut stream_reader = BufReader::new(read_stream);
    let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();

    let locator = BlockLocator::from(locator_hash.to_vec());
    let stop_hash: BlockHash = BlockHash::from_slice(&[0; 32]).unwrap();
    let expected_msg = GetHeadersMessage {
        version: INVALID_CB_NO_BAN_VERSION,
        locator_hashes: locator,
        stop_hash,
    };

    match net_msg.payload() {
        NetworkMessage::GetHeaders(msg) => { assert_eq!(msg, &expected_msg) },
        _ => panic!("expected headers message"),
    }
}

fn read_verack(read_stream: TcpStream) {
    let mut stream_reader = BufReader::new(read_stream);
    let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();

    match net_msg.payload() {
        NetworkMessage::Verack => {},
        _ => panic!("expected verack message"),
    }
}

fn read_version(read_stream: TcpStream) {
    let mut stream_reader = BufReader::new(read_stream);
    let msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();

    match msg.payload() {
        NetworkMessage::Version(_) => {},
        _ => panic!("expected version message"),
    }
}

fn read_wtxid(read_stream: TcpStream) {
    let mut stream_reader = BufReader::new(read_stream);
    let net_msg = RawNetworkMessage::consensus_decode(&mut stream_reader).unwrap();
    match net_msg.payload() {
        NetworkMessage::WtxidRelay => {},
        _ => panic!("expected WtxidRelay msg"),
    }
}

fn empty_block() -> Block {
    let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
    let header = Header {
        version: Version::TWO,
        prev_blockhash: genesis_block_hash,
        merkle_root: TxMerkleNode::all_zeros(),
        time: 0,
        bits: CompactTarget::default(),
        nonce: 0,
    };

    Block {
        header,
        txdata: vec![]
    }
}

fn write_block_message(mut socket: &TcpStream, block: Block) {
    let block_msg = NetworkMessage::Block(block);
    let raw_block_msg = RawNetworkMessage::new(
        bitcoin::Network::Signet.magic(),
        block_msg
    );

    let _ = socket.write_all(encode::serialize(&raw_block_msg).as_slice());
}

fn write_header_message(mut socket: &TcpStream, headers: Vec<Header>) {
    let header_msg = NetworkMessage::Headers(headers);
    let raw_header_msg = RawNetworkMessage::new(
        bitcoin::Network::Signet.magic(),
        header_msg,
    );
    let _ = socket.write_all(encode::serialize(&raw_header_msg).as_slice());
}

fn write_inv_request(mut socket: &TcpStream) {
    let hash = Hash::all_zeros();
    let inv = Inventory::Block(hash); 
    let inv_msg = NetworkMessage::Inv(vec![inv]);
    let raw_inv_msg = RawNetworkMessage::new(
        bitcoin::Network::Signet.magic(),
        inv_msg
    );

    let _ = socket.write_all(encode::serialize(&raw_inv_msg).as_slice());
}

fn write_ping(mut socket: &TcpStream) {
    let nonce: u64 = bitcoin::secp256k1::rand::thread_rng().r#gen();
    let ping = NetworkMessage::Ping(nonce);
    let ping_msg = RawNetworkMessage::new(
        bitcoin::Network::Signet.magic(),
        ping,
    );
    let _ = socket.write_all(encode::serialize(&ping_msg).as_slice());
}

fn write_verack(mut socket: &TcpStream) {
    let verack = RawNetworkMessage::new(
        bitcoin::Network::Signet.magic(),
        NetworkMessage::Verack,
    );
    let _ = socket.write_all(encode::serialize(&verack).as_slice());
}

fn write_version(mut socket: &TcpStream, version: u32) {
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 0);
    let version_message = build_version_message(address, version);
    let network = Network::Signet;
    let hand_shake_response = RawNetworkMessage::new(network.magic(), version_message);
    let _ = socket.write_all(encode::serialize(&hand_shake_response).as_slice());
}

/// Tests error case where a ping message is sent prior to a handshake being performed.
pub fn ping_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_ping(&socket);

            assert_response_error(&socket.try_clone().unwrap());
        }
    });

    (socket, handle)
}

/// Tests error case where a verack message is sent prior to a handshake being performed.
pub fn verack_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_verack(&socket);

            assert_response_error(&socket.try_clone().unwrap());
        }
    });

    (socket, handle)
}

/// Tests error case where a header message is sent prior to a handshake being performed.
pub fn header_request_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_header_message(&socket, vec![]);

            assert_response_error(&socket.try_clone().unwrap());
        }
    });

    (socket, handle)
}

/// Tests error case where a block message is sent prior to a handshake being performed.
pub fn block_message_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_block_message(&socket, empty_block());

            assert_response_error(&socket.try_clone().unwrap());
        }
    });

    (socket, handle)
}

/// Tests error case where an inv message is sent prior to a handshake being performed.
pub fn inv_request_before_sending_version() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_inv_request(&socket);

            assert_response_error(&socket.try_clone().unwrap());
        }
    });

    (socket, handle)
}

/// Simply listens to the first message asserting it's a Version Message.
pub fn version_message_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
        };
    });

    (socket, handle)
}

/// Handles P2P handshake using protocol version 70015.
pub fn handshake_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_version(&socket, INVALID_CB_NO_BAN_VERSION);
            read_verack(socket.try_clone().unwrap());
            write_verack(&socket);
        }
    });

    (socket, handle)
}

/// Handles initial block download scenario.
///
/// Performs a handshake, then performs a blocks first IBD.  That is, the requesting client sends
/// the header it lasts knows about.  In the case of IBD, the client will send the Genesis block
/// to this phantom-node handler.  In a real IBD, 2k headers would be sent to the node, however
/// this simpler tester only sends 1 header which uses the genesis block as the prev_blockhash.
/// The client then turns around and requests that block from phantom-node.  The client is served
/// that block, and when the client asks for the next, and empty array is sent signifying it is
/// all caught up in this test scenario.
pub fn ibd_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            // handshake
            read_version(socket.try_clone().unwrap());
            write_version(&socket, INVALID_CB_NO_BAN_VERSION);
            read_verack(socket.try_clone().unwrap());
            write_verack(&socket);

            let genesis_block_hash = GENESIS_BLOCKHASH.parse().unwrap();
            read_headers(socket.try_clone().unwrap(), &[genesis_block_hash]);

            // the first header - note that the genesis block hash is the prev_blockhash. 
            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            let first_header = Header {
                version: Version::TWO,
                prev_blockhash: genesis_block_hash,
                merkle_root: TxMerkleNode::all_zeros(),
                time: 0,
                bits: CompactTarget::default(),
                nonce: 0,
            };

            write_header_message(&socket, vec![first_header]);
            read_get_data(socket.try_clone().unwrap());
            write_block_message(&socket, empty_block());

            let block_hash = first_header.block_hash();
            read_headers(socket.try_clone().unwrap(), &[block_hash]);

            write_header_message(&socket, vec![]);
        }
    });

    (socket, handle)
}

/// Handles scenario where a node resumes from a non-empty state.
pub fn resume_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            // handshake
            read_version(socket.try_clone().unwrap());
            write_version(&socket, INVALID_CB_NO_BAN_VERSION);
            read_verack(socket.try_clone().unwrap());
            write_verack(&socket);

            let block_hash = create_block_hash(1); 
            let mut locator = vec![];
            locator.push(block_hash);

            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            locator.push(genesis_block_hash);

            read_headers(socket.try_clone().unwrap(), &locator);
        }
    });

    (socket, handle)
}

// the node sends a block that has been orphaned and phantom-node responds with the
// block that replaces the orphaned block.
pub fn resume_from_orphan_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            // handshake
            read_version(socket.try_clone().unwrap());
            write_version(&socket, INVALID_CB_NO_BAN_VERSION);
            read_verack(socket.try_clone().unwrap());
            write_verack(&socket);

            let block_hash = create_block_hash(0);
            let mut locator = vec![];
            locator.push(block_hash);

            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            locator.push(genesis_block_hash);

            // read the orpphan block
            read_headers(socket.try_clone().unwrap(), &locator);

            // the first header - note that the genesis block hash is the prev_blockhash.
            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            let first_header = Header {
                version: Version::TWO,
                prev_blockhash: genesis_block_hash,
                merkle_root: TxMerkleNode::all_zeros(),
                time: 0,
                bits: CompactTarget::default(),
                nonce: 0,
            };

            // respond with block that's not an orphan but has the same parent (genesis block).
            write_header_message(&socket, vec![first_header]);

            // client requests orphan replacement.
            read_get_data(socket.try_clone().unwrap());

            // send non-orphan block
            write_block_message(&socket, empty_block());

            let block_hash = first_header.block_hash();

            // client asks for next block after non-orphan
            read_headers(socket.try_clone().unwrap(), &[block_hash]);

            write_header_message(&socket, vec![]);
        }
    });

    (socket, handle)
}

// the node requests a known block.
pub fn defined_block_handler(blocks: Vec<bitcoin::blockdata::block::Block>) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_version(&socket, INVALID_CB_NO_BAN_VERSION);
            read_verack(socket.try_clone().unwrap());
            write_verack(&socket);

            let genesis_block_hash = GENESIS_BLOCKHASH.parse().unwrap();
            read_headers(socket.try_clone().unwrap(), &[genesis_block_hash]);

            let headers = blocks.iter().map(|b| b.header).collect();
            write_header_message(&socket, headers);

            read_get_data(socket.try_clone().unwrap());

            // respond with block that's not an orphan but has the same parent (genesis block).
            for block in blocks {
                write_block_message(&socket, block);
            }
        }
    });

    (socket, handle)
}

// the node sends a block that has been orphaned and another block that builds off of it.
// phantom node sends a replacement for the orphan block.
pub fn resume_from_multiple_orphan_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();
    panic::set_hook(Box::new(|_| {}));

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            // handshake
            read_version(socket.try_clone().unwrap());
            write_version(&socket, INVALID_CB_NO_BAN_VERSION);
            read_verack(socket.try_clone().unwrap());
            write_verack(&socket);

            let mut locator = vec![];

            let block_hash = create_block_hash(1);
            locator.push(block_hash);

            let block_hash = create_block_hash(0);
            locator.push(block_hash);

            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            locator.push(genesis_block_hash);

            // read the orphan blocks
            read_headers(socket.try_clone().unwrap(), &locator);

            // the first header - note that the genesis block hash is the prev_blockhash.
            let genesis_block_hash: BlockHash = GENESIS_BLOCKHASH.parse().unwrap();
            let first_header = Header {
                version: Version::TWO,
                prev_blockhash: genesis_block_hash,
                merkle_root: TxMerkleNode::all_zeros(),
                time: 0,
                bits: CompactTarget::default(),
                nonce: 0,
            };

            // respond with block that's not an orphan but has the same parent (genesis block).
            write_header_message(&socket, vec![first_header]);

            // client requests orphan replacement.
            read_get_data(socket.try_clone().unwrap());

            // send non-orphan block
            write_block_message(&socket, empty_block());

            let block_hash = first_header.block_hash();

            // client asks for next block after non-orphan
            read_headers(socket.try_clone().unwrap(), &[block_hash]);

            write_header_message(&socket, vec![]);
        }
    });

    (socket, handle)
}

// Performs P2P handshake using protocol version 70016.
pub fn handshake_wtxid_handler() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
        if let Ok((socket, _)) = listener.accept() {
            read_version(socket.try_clone().unwrap());
            write_version(&socket, WTXID_RELAY_VERSION);
            read_wtxid(socket.try_clone().unwrap());
            read_addr_v2(socket.try_clone().unwrap());
            write_verack(&socket);
            read_verack(socket.try_clone().unwrap());
        }
    });

    (socket, handle)
}

#[cfg(test)]
mod tests {}
