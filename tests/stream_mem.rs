use openjp2::Stream;

#[test]
fn memory_writer_produces_bytes_and_offsets_track() {
    let mut s = Stream::new_memory_writer(16);
    assert_eq!(s.tell(), 0);
    s.write(b"abc").unwrap();
    assert_eq!(s.tell(), 3);
    s.write(b"defgh").unwrap();
    assert_eq!(s.tell(), 8);

    let bytes = s.into_bytes().unwrap();
    assert_eq!(&bytes, b"abcdefgh");
}

#[test]
fn memory_reader_reads_and_offsets_track() {
    let mut s = Stream::from_bytes(16, b"hello world".to_vec());
    assert!(s.is_input());
    assert_eq!(s.tell(), 0);

    let mut buf = [0u8; 5];
    let n = s.read(&mut buf).unwrap();
    assert_eq!(n, 5);
    assert_eq!(&buf, b"hello");
    assert_eq!(s.tell(), 5);
}
