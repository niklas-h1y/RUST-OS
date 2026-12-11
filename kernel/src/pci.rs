//! PCI configuration-space discovery using mechanism #1 (Rust I/O port access).
use crate::serial;
unsafe fn read_config(address:u32)->u32 {
    unsafe {
        core::arch::asm!("out dx, eax", in("dx") 0x0cf8u16, in("eax") address, options(nomem,nostack,preserves_flags));
        let value:u32;
        core::arch::asm!("in eax, dx", in("dx") 0x0cfcu16, out("eax") value, options(nomem,nostack,preserves_flags));
        value
    }
}
fn config(bus:u8,device:u8,function:u8,offset:u8)->u32 {
    let address=0x8000_0000u32|((bus as u32)<<16)|((device as u32)<<11)|((function as u32)<<8)|((offset as u32)&0xfc);
    unsafe { read_config(address) }
}
pub fn discover()->u32 {
    let mut found=0u32; let mut reported=0u32; let mut storage=0u32;
    for bus in 0..=u8::MAX { for device in 0..32u8 {
        let id=config(bus,device,0,0);
        if id as u16==0xffff {continue;}
        let header=config(bus,device,0,0x0c);
        let functions=if (header>>23)&1!=0 {8} else {1};
        for function in 0..functions {
            let value=if function==0{id}else{config(bus,device,function,0)};
            if value as u16==0xffff {continue;}
            found+=1;
            let class=config(bus,device,function,0x08);
            if (class>>24) as u8==0x01 {
                storage+=1;
                serial::log_info("PCI storage controller detected");
                serial::write_str("PCI storage controller class/subclass/prog-if=0x");
                serial::write_hex_u64(((class>>8)&0x00ff_ffff) as u64);
                serial::write_str(" at "); serial::write_u32(bus as u32); serial::write_byte(b':');
                serial::write_u32(device as u32); serial::write_byte(b'.'); serial::write_u32(function as u32);
                serial::write_str("\n");
            }
            if reported<8 {
                serial::write_str("PCI "); serial::write_u32(bus as u32); serial::write_byte(b':');
                serial::write_u32(device as u32); serial::write_byte(b'.'); serial::write_u32(function as u32);
                serial::write_str(" vendor=0x"); serial::write_hex_u64((value&0xffff) as u64);
                serial::write_str(" device=0x"); serial::write_hex_u64((value>>16) as u64);
                serial::write_str("\n"); reported+=1;
            }
        }
    }}
    if storage==0 { serial::log_warn("No PCI mass-storage controller detected"); }
    serial::write_str("PCI storage controllers found: "); serial::write_u32(storage); serial::write_str("\n");
    serial::write_str("PCI discovery complete; devices found: "); serial::write_u32(found); serial::write_str("\n");
    found
}
