use alloc::string::ToString as _;

use bytesize::ByteSize;
use bytesize_rate::ByteRate;

pub fn create_byte_size() {
    ByteSize::kib(44).to_string();
}

pub fn create_byte_rate() {
    ByteRate::per_second(ByteSize::kib(44))
        .display()
        .si_bits()
        .to_string();
}
