/* test_crc32.rs -- crc32 unit test
 * Copyright (C) 2019-2021 IBM Corporation
 * Authors: Rogerio Alves    <rogealve@br.ibm.com>
 *          Matheus Castanho <msc@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

#[allow(unused_imports)]
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
use crate::test_cpu_features::*;
use std::ffi::{c_ulong, c_void};
use std::ptr::null;
use z::arch_functions::*;
use z::zutil_p::*;

struct crc32_test {
    crc: c_ulong,
    buf: *const u8,
    len: usize,
    expect: c_ulong,
}

#[repr(align(16))]
struct aligned16<T>(T);

const fn setup_buf() -> aligned16<[u8; 32768]> {
    let mut fullwin_buf = [0; 32768];
    let mut i = 0;
    while i < 32768 {
        let ic: u8 = (i % 256) as u8;
        fullwin_buf[i] = ic;
        i += 1;
    }

    aligned16(fullwin_buf)
}

static buf32k: aligned16<[u8; 32768]> = setup_buf();

const tests: &[crc32_test] = &[
    crc32_test { crc: 0x0, buf: null(), len: 0, expect: 0x0 },
    crc32_test { crc: 0xffffffff, buf: null(), len: 0, expect: 0x0 },
    crc32_test { crc: 0x0, buf: null(), len: 255, expect: 0x0 }, /* BZ 174799. */
    crc32_test { crc: 0x0, buf: null(), len: 256, expect: 0x0 },
    crc32_test { crc: 0x0, buf: null(), len: 257, expect: 0x0 },
    crc32_test { crc: 0x0, buf: null(), len: 32767, expect: 0x0 },
    crc32_test { crc: 0x0, buf: null(), len: 32768, expect: 0x0 },
    crc32_test { crc: 0x0, buf: null(), len: 32769, expect: 0x0 },
    crc32_test { crc: 0x0, buf: c"".as_ptr() as *const u8, len: 0, expect: 0x0 },
    crc32_test { crc: 0xffffffff, buf: c"".as_ptr() as *const u8, len: 0, expect: 0xffffffff },
    crc32_test { crc: 0x0, buf: c"abacus".as_ptr() as *const u8, len: 6, expect: 0xc3d7115b },
    crc32_test { crc: 0x0, buf: c"backlog".as_ptr() as *const u8, len: 7, expect: 0x269205 },
    crc32_test { crc: 0x0, buf: c"campfire".as_ptr() as *const u8, len: 8, expect: 0x22a515f8 },
    crc32_test { crc: 0x0, buf: c"delta".as_ptr() as *const u8, len: 5, expect: 0x9643fed9 },
    crc32_test { crc: 0x0, buf: c"executable".as_ptr() as *const u8, len: 10, expect: 0xd68eda01 },
    crc32_test { crc: 0x0, buf: c"file".as_ptr() as *const u8, len: 4, expect: 0x8c9f3610 },
    crc32_test { crc: 0x0, buf: c"greatest".as_ptr() as *const u8, len: 8, expect: 0xc1abd6cd },
    crc32_test { crc: 0x0, buf: c"hello".as_ptr() as *const u8, len: 5, expect: 0x3610a686 },
    crc32_test { crc: 0x0, buf: c"inverter".as_ptr() as *const u8, len: 8, expect: 0xc9e962c9 },
    crc32_test { crc: 0x0, buf: c"jigsaw".as_ptr() as *const u8, len: 6, expect: 0xce4e3f69 },
    crc32_test { crc: 0x0, buf: c"karate".as_ptr() as *const u8, len: 6, expect: 0x890be0e2 },
    crc32_test { crc: 0x0, buf: c"landscape".as_ptr() as *const u8, len: 9, expect: 0xc4e0330b },
    crc32_test { crc: 0x0, buf: c"machine".as_ptr() as *const u8, len: 7, expect: 0x1505df84 },
    crc32_test { crc: 0x0, buf: c"nanometer".as_ptr() as *const u8, len: 9, expect: 0xd4e19f39 },
    crc32_test { crc: 0x0, buf: c"oblivion".as_ptr() as *const u8, len: 8, expect: 0xdae9de77 },
    crc32_test { crc: 0x0, buf: c"panama".as_ptr() as *const u8, len: 6, expect: 0x66b8979c },
    crc32_test { crc: 0x0, buf: c"quest".as_ptr() as *const u8, len: 5, expect: 0x4317f817 },
    crc32_test { crc: 0x0, buf: c"resource".as_ptr() as *const u8, len: 8, expect: 0xbc91f416 },
    crc32_test { crc: 0x0, buf: c"secret".as_ptr() as *const u8, len: 6, expect: 0x5ca2e8e5 },
    crc32_test { crc: 0x0, buf: c"test".as_ptr() as *const u8, len: 4, expect: 0xd87f7e0c },
    crc32_test { crc: 0x0, buf: c"ultimate".as_ptr() as *const u8, len: 8, expect: 0x3fc79b0b },
    crc32_test { crc: 0x0, buf: c"vector".as_ptr() as *const u8, len: 6, expect: 0x1b6e485b },
    crc32_test { crc: 0x0, buf: c"walrus".as_ptr() as *const u8, len: 6, expect: 0xbe769b97 },
    crc32_test { crc: 0x0, buf: c"xeno".as_ptr() as *const u8, len: 4, expect: 0xe7a06444 },
    crc32_test { crc: 0x0, buf: c"yelling".as_ptr() as *const u8, len: 7, expect: 0xfe3944e5 },
    crc32_test { crc: 0x0, buf: c"zlib".as_ptr() as *const u8, len: 4, expect: 0x73887d3a },
    crc32_test { crc: 0x0, buf: c"4BJD7PocN1VqX0jXVpWB".as_ptr() as *const u8, len: 20, expect: 0xd487a5a1 },
    crc32_test { crc: 0x0, buf: c"F1rPWI7XvDs6nAIRx41l".as_ptr() as *const u8, len: 20, expect: 0x61a0132e },
    crc32_test { crc: 0x0, buf: c"ldhKlsVkPFOveXgkGtC2".as_ptr() as *const u8, len: 20, expect: 0xdf02f76 },
    crc32_test { crc: 0x0, buf: c"5KKnGOOrs8BvJ35iKTOS".as_ptr() as *const u8, len: 20, expect: 0x579b2b0a },
    crc32_test { crc: 0x0, buf: c"0l1tw7GOcem06Ddu7yn4".as_ptr() as *const u8, len: 20, expect: 0xf7d16e2d },
    crc32_test { crc: 0x0, buf: c"MCr47CjPIn9R1IvE1Tm5".as_ptr() as *const u8, len: 20, expect: 0x731788f5 },
    crc32_test { crc: 0x0, buf: c"UcixbzPKTIv0SvILHVdO".as_ptr() as *const u8, len: 20, expect: 0x7112bb11 },
    crc32_test { crc: 0x0, buf: c"dGnAyAhRQDsWw0ESou24".as_ptr() as *const u8, len: 20, expect: 0xf32a0dac },
    crc32_test { crc: 0x0, buf: c"di0nvmY9UYMYDh0r45XT".as_ptr() as *const u8, len: 20, expect: 0x625437bb },
    crc32_test { crc: 0x0, buf: c"2XKDwHfAhFsV0RhbqtvH".as_ptr() as *const u8, len: 20, expect: 0x896930f9 },
    crc32_test { crc: 0x0, buf: c"ZhrANFIiIvRnqClIVyeD".as_ptr() as *const u8, len: 20, expect: 0x8579a37 },
    crc32_test { crc: 0x0, buf: c"v7Q9ehzioTOVeDIZioT1".as_ptr() as *const u8, len: 20, expect: 0x632aa8e0 },
    crc32_test { crc: 0x0, buf: c"Yod5hEeKcYqyhfXbhxj2".as_ptr() as *const u8, len: 20, expect: 0xc829af29 },
    crc32_test { crc: 0x0, buf: c"GehSWY2ay4uUKhehXYb0".as_ptr() as *const u8, len: 20, expect: 0x1b08b7e8 },
    crc32_test { crc: 0x0, buf: c"kwytJmq6UqpflV8Y8GoE".as_ptr() as *const u8, len: 20, expect: 0x4e33b192 },
    crc32_test { crc: 0x0, buf: c"70684206568419061514".as_ptr() as *const u8, len: 20, expect: 0x59a179f0 },
    crc32_test { crc: 0x0, buf: c"42015093765128581010".as_ptr() as *const u8, len: 20, expect: 0xcd1013d7 },
    crc32_test { crc: 0x0, buf: c"88214814356148806939".as_ptr() as *const u8, len: 20, expect: 0xab927546 },
    crc32_test { crc: 0x0, buf: c"43472694284527343838".as_ptr() as *const u8, len: 20, expect: 0x11f3b20c },
    crc32_test { crc: 0x0, buf: c"49769333513942933689".as_ptr() as *const u8, len: 20, expect: 0xd562d4ca },
    crc32_test { crc: 0x0, buf: c"54979784887993251199".as_ptr() as *const u8, len: 20, expect: 0x233395f7 },
    crc32_test { crc: 0x0, buf: c"58360544869206793220".as_ptr() as *const u8, len: 20, expect: 0x2d167fd5 },
    crc32_test { crc: 0x0, buf: c"27347953487840714234".as_ptr() as *const u8, len: 20, expect: 0x8b5108ba },
    crc32_test { crc: 0x0, buf: c"07650690295365319082".as_ptr() as *const u8, len: 20, expect: 0xc46b3cd8 },
    crc32_test { crc: 0x0, buf: c"42655507906821911703".as_ptr() as *const u8, len: 20, expect: 0xc10b2662 },
    crc32_test { crc: 0x0, buf: c"29977409200786225655".as_ptr() as *const u8, len: 20, expect: 0xc9a0f9d2 },
    crc32_test { crc: 0x0, buf: c"85181542907229116674".as_ptr() as *const u8, len: 20, expect: 0x9341357b },
    crc32_test { crc: 0x0, buf: c"87963594337989416799".as_ptr() as *const u8, len: 20, expect: 0xf0424937 },
    crc32_test { crc: 0x0, buf: c"21395988329504168551".as_ptr() as *const u8, len: 20, expect: 0xd7c4c31f },
    crc32_test { crc: 0x0, buf: c"51991013580943379423".as_ptr() as *const u8, len: 20, expect: 0xf11edcc4 },
    crc32_test { crc: 0x0, buf: c"*]+@!);({_$;}[_},?{?;(_?,=-][@".as_ptr() as *const u8, len: 30, expect: 0x40795df4 },
    crc32_test { crc: 0x0, buf: c"_@:_).&(#.[:[{[:)$++-($_;@[)}+".as_ptr() as *const u8, len: 30, expect: 0xdd61a631 },
    crc32_test { crc: 0x0, buf: c"&[!,[$_==}+.]@!;*(+},[;:)$;)-@".as_ptr() as *const u8, len: 30, expect: 0xca907a99 },
    crc32_test { crc: 0x0, buf: c"]{.[.+?+[[=;[?}_#&;[=)__$$:+=_".as_ptr() as *const u8, len: 30, expect: 0xf652deac },
    crc32_test { crc: 0x0, buf: c"-%.)=/[@].:.(:,()$;=%@-$?]{%+%".as_ptr() as *const u8, len: 30, expect: 0xaf39a5a9 },
    crc32_test { crc: 0x0, buf: c"+]#$(@&.=:,*];/.!]%/{:){:@(;)$".as_ptr() as *const u8, len: 30, expect: 0x6bebb4cf },
    crc32_test { crc: 0x0, buf: c")-._.:?[&:.=+}(*$/=!.${;(=$@!}".as_ptr() as *const u8, len: 30, expect: 0x76430bac },
    crc32_test { crc: 0x0, buf: c":(_*&%/[[}+,?#$&*+#[([*-/#;%(]".as_ptr() as *const u8, len: 30, expect: 0x6c80c388 },
    crc32_test { crc: 0x0, buf: c"{[#-;:$/{)(+[}#]/{&!%(@)%:@-$:".as_ptr() as *const u8, len: 30, expect: 0xd54d977d },
    crc32_test { crc: 0x0, buf: c"_{$*,}(&,@.)):=!/%(&(,,-?$}}}!".as_ptr() as *const u8, len: 30, expect: 0xe3966ad5 },
    crc32_test { crc: 0x0, buf: c"e$98KNzqaV)Y:2X?]77].{gKRD4G5{mHZk,Z)SpU%L3FSgv!Wb8MLAFdi{+fp)c,@8m6v)yXg@]HBDFk?.4&}g5_udE*JHCiH=aL".as_ptr() as *const u8, len: 100, expect: 0xe7c71db9 },
    crc32_test { crc: 0x0, buf: c"r*Fd}ef+5RJQ;+W=4jTR9)R*p!B;]Ed7tkrLi;88U7g@3v!5pk2X6D)vt,.@N8c]@yyEcKi[vwUu@.Ppm@C6%Mv*3Nw}Y,58_aH)".as_ptr() as *const u8, len: 100, expect: 0xeaa52777 },
    crc32_test { crc: 0x0, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 100, expect: 0xcd472048 },
    crc32_test { crc: 0x7a30360d, buf: c"abacus".as_ptr() as *const u8, len: 6, expect: 0xf8655a84 },
    crc32_test { crc: 0x6fd767ee, buf: c"backlog".as_ptr() as *const u8, len: 7, expect: 0x1ed834b1 },
    crc32_test { crc: 0xefeb7589, buf: c"campfire".as_ptr() as *const u8, len: 8, expect: 0x686cfca },
    crc32_test { crc: 0x61cf7e6b, buf: c"delta".as_ptr() as *const u8, len: 5, expect: 0x1554e4b1 },
    crc32_test { crc: 0xdc712e2, buf: c"executable".as_ptr() as *const u8, len: 10, expect: 0x761b4254 },
    crc32_test { crc: 0xad23c7fd, buf: c"file".as_ptr() as *const u8, len: 4, expect: 0x7abdd09b },
    crc32_test { crc: 0x85cb2317, buf: c"greatest".as_ptr() as *const u8, len: 8, expect: 0x4ba91c6b },
    crc32_test { crc: 0x9eed31b0, buf: c"inverter".as_ptr() as *const u8, len: 8, expect: 0xd5e78ba5 },
    crc32_test { crc: 0xb94f34ca, buf: c"jigsaw".as_ptr() as *const u8, len: 6, expect: 0x23649109 },
    crc32_test { crc: 0xab058a2, buf: c"karate".as_ptr() as *const u8, len: 6, expect: 0xc5591f41 },
    crc32_test { crc: 0x5bff2b7a, buf: c"landscape".as_ptr() as *const u8, len: 9, expect: 0xf10eb644 },
    crc32_test { crc: 0x605c9a5f, buf: c"machine".as_ptr() as *const u8, len: 7, expect: 0xbaa0a636 },
    crc32_test { crc: 0x51bdeea5, buf: c"nanometer".as_ptr() as *const u8, len: 9, expect: 0x6af89afb },
    crc32_test { crc: 0x85c21c79, buf: c"oblivion".as_ptr() as *const u8, len: 8, expect: 0xecae222b },
    crc32_test { crc: 0x97216f56, buf: c"panama".as_ptr() as *const u8, len: 6, expect: 0x47dffac4 },
    crc32_test { crc: 0x18444af2, buf: c"quest".as_ptr() as *const u8, len: 5, expect: 0x70c2fe36 },
    crc32_test { crc: 0xbe6ce359, buf: c"resource".as_ptr() as *const u8, len: 8, expect: 0x1471d925 },
    crc32_test { crc: 0x843071f1, buf: c"secret".as_ptr() as *const u8, len: 6, expect: 0x50c9a0db },
    crc32_test { crc: 0xf2480c60, buf: c"ultimate".as_ptr() as *const u8, len: 8, expect: 0xf973daf8 },
    crc32_test { crc: 0x2d2feb3d, buf: c"vector".as_ptr() as *const u8, len: 6, expect: 0x344ac03d },
    crc32_test { crc: 0x7490310a, buf: c"walrus".as_ptr() as *const u8, len: 6, expect: 0x6d1408ef },
    crc32_test { crc: 0x97d247d4, buf: c"xeno".as_ptr() as *const u8, len: 4, expect: 0xe62670b5 },
    crc32_test { crc: 0x93cf7599, buf: c"yelling".as_ptr() as *const u8, len: 7, expect: 0x1b36da38 },
    crc32_test { crc: 0x73c84278, buf: c"zlib".as_ptr() as *const u8, len: 4, expect: 0x6432d127 },
    crc32_test { crc: 0x228a87d1, buf: c"4BJD7PocN1VqX0jXVpWB".as_ptr() as *const u8, len: 20, expect: 0x997107d0 },
    crc32_test { crc: 0xa7a048d0, buf: c"F1rPWI7XvDs6nAIRx41l".as_ptr() as *const u8, len: 20, expect: 0xdc567274 },
    crc32_test { crc: 0x1f0ded40, buf: c"ldhKlsVkPFOveXgkGtC2".as_ptr() as *const u8, len: 20, expect: 0xdcc63870 },
    crc32_test { crc: 0xa804a62f, buf: c"5KKnGOOrs8BvJ35iKTOS".as_ptr() as *const u8, len: 20, expect: 0x6926cffd },
    crc32_test { crc: 0x508fae6a, buf: c"0l1tw7GOcem06Ddu7yn4".as_ptr() as *const u8, len: 20, expect: 0xb52b38bc },
    crc32_test { crc: 0xe5adaf4f, buf: c"MCr47CjPIn9R1IvE1Tm5".as_ptr() as *const u8, len: 20, expect: 0xf83b8178 },
    crc32_test { crc: 0x67136a40, buf: c"UcixbzPKTIv0SvILHVdO".as_ptr() as *const u8, len: 20, expect: 0xc5213070 },
    crc32_test { crc: 0xb00c4a10, buf: c"dGnAyAhRQDsWw0ESou24".as_ptr() as *const u8, len: 20, expect: 0xbc7648b0 },
    crc32_test { crc: 0x2e0c84b5, buf: c"di0nvmY9UYMYDh0r45XT".as_ptr() as *const u8, len: 20, expect: 0xd8123a72 },
    crc32_test { crc: 0x81238d44, buf: c"2XKDwHfAhFsV0RhbqtvH".as_ptr() as *const u8, len: 20, expect: 0xd5ac5620 },
    crc32_test { crc: 0xf853aa92, buf: c"ZhrANFIiIvRnqClIVyeD".as_ptr() as *const u8, len: 20, expect: 0xceae099d },
    crc32_test { crc: 0x5a692325, buf: c"v7Q9ehzioTOVeDIZioT1".as_ptr() as *const u8, len: 20, expect: 0xb07d2b24 },
    crc32_test { crc: 0x3275b9f, buf: c"Yod5hEeKcYqyhfXbhxj2".as_ptr() as *const u8, len: 20, expect: 0x24ce91df },
    crc32_test { crc: 0x38371feb, buf: c"GehSWY2ay4uUKhehXYb0".as_ptr() as *const u8, len: 20, expect: 0x707b3b30 },
    crc32_test { crc: 0xafc8bf62, buf: c"kwytJmq6UqpflV8Y8GoE".as_ptr() as *const u8, len: 20, expect: 0x16abc6a9 },
    crc32_test { crc: 0x9b07db73, buf: c"70684206568419061514".as_ptr() as *const u8, len: 20, expect: 0xae1fb7b7 },
    crc32_test { crc: 0xe75b214, buf: c"42015093765128581010".as_ptr() as *const u8, len: 20, expect: 0xd4eecd2d },
    crc32_test { crc: 0x72d0fe6f, buf: c"88214814356148806939".as_ptr() as *const u8, len: 20, expect: 0x4660ec7 },
    crc32_test { crc: 0xf857a4b1, buf: c"43472694284527343838".as_ptr() as *const u8, len: 20, expect: 0xfd8afdf7 },
    crc32_test { crc: 0x54b8e14, buf: c"49769333513942933689".as_ptr() as *const u8, len: 20, expect: 0xc6d1b5f2 },
    crc32_test { crc: 0xd6aa5616, buf: c"54979784887993251199".as_ptr() as *const u8, len: 20, expect: 0x32476461 },
    crc32_test { crc: 0x11e63098, buf: c"58360544869206793220".as_ptr() as *const u8, len: 20, expect: 0xd917cf1a },
    crc32_test { crc: 0xbe92385, buf: c"27347953487840714234".as_ptr() as *const u8, len: 20, expect: 0x4ad14a12 },
    crc32_test { crc: 0x49511de0, buf: c"07650690295365319082".as_ptr() as *const u8, len: 20, expect: 0xe37b5c6c },
    crc32_test { crc: 0x3db13bc1, buf: c"42655507906821911703".as_ptr() as *const u8, len: 20, expect: 0x7cc497f1 },
    crc32_test { crc: 0xbb899bea, buf: c"29977409200786225655".as_ptr() as *const u8, len: 20, expect: 0x99781bb2 },
    crc32_test { crc: 0xf6cd9436, buf: c"85181542907229116674".as_ptr() as *const u8, len: 20, expect: 0x132256a1 },
    crc32_test { crc: 0x9109e6c3, buf: c"87963594337989416799".as_ptr() as *const u8, len: 20, expect: 0xbfdb2c83 },
    crc32_test { crc: 0x75770fc, buf: c"21395988329504168551".as_ptr() as *const u8, len: 20, expect: 0x8d9d1e81 },
    crc32_test { crc: 0x69b1d19b, buf: c"51991013580943379423".as_ptr() as *const u8, len: 20, expect: 0x7b6d4404 },
    crc32_test { crc: 0xc6132975, buf: c"*]+@!);({_$;}[_},?{?;(_?,=-][@".as_ptr() as *const u8, len: 30, expect: 0x8619f010 },
    crc32_test { crc: 0xd58cb00c, buf: c"_@:_).&(#.[:[{[:)$++-($_;@[)}+".as_ptr() as *const u8, len: 30, expect: 0x15746ac3 },
    crc32_test { crc: 0xb63b8caa, buf: c"&[!,[$_==}+.]@!;*(+},[;:)$;)-@".as_ptr() as *const u8, len: 30, expect: 0xaccf812f },
    crc32_test { crc: 0x8a45a2b8, buf: c"]{.[.+?+[[=;[?}_#&;[=)__$$:+=_".as_ptr() as *const u8, len: 30, expect: 0x78af45de },
    crc32_test { crc: 0xcbe95b78, buf: c"-%.)=/[@].:.(:,()$;=%@-$?]{%+%".as_ptr() as *const u8, len: 30, expect: 0x25b06b59 },
    crc32_test { crc: 0x4ef8a54b, buf: c"+]#$(@&.=:,*];/.!]%/{:){:@(;)$".as_ptr() as *const u8, len: 30, expect: 0x4ba0d08f },
    crc32_test { crc: 0x76ad267a, buf: c")-._.:?[&:.=+}(*$/=!.${;(=$@!}".as_ptr() as *const u8, len: 30, expect: 0xe26b6aac },
    crc32_test { crc: 0x569e613c, buf: c":(_*&%/[[}+,?#$&*+#[([*-/#;%(]".as_ptr() as *const u8, len: 30, expect: 0x7e2b0a66 },
    crc32_test { crc: 0x36aa61da, buf: c"{[#-;:$/{)(+[}#]/{&!%(@)%:@-$:".as_ptr() as *const u8, len: 30, expect: 0xb3430dc7 },
    crc32_test { crc: 0xf67222df, buf: c"_{$*,}(&,@.)):=!/%(&(,,-?$}}}!".as_ptr() as *const u8, len: 30, expect: 0x626c17a },
    crc32_test { crc: 0x74b34fd3, buf: c"e$98KNzqaV)Y:2X?]77].{gKRD4G5{mHZk,Z)SpU%L3FSgv!Wb8MLAFdi{+fp)c,@8m6v)yXg@]HBDFk?.4&}g5_udE*JHCiH=aL".as_ptr() as *const u8, len: 100, expect: 0xccf98060 },
    crc32_test { crc: 0x351fd770, buf: c"r*Fd}ef+5RJQ;+W=4jTR9)R*p!B;]Ed7tkrLi;88U7g@3v!5pk2X6D)vt,.@N8c]@yyEcKi[vwUu@.Ppm@C6%Mv*3Nw}Y,58_aH)".as_ptr() as *const u8, len: 100, expect: 0xd8b95312 },
    crc32_test { crc: 0xc45aef77, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 100, expect: 0xbb1c9912 },
    crc32_test { crc: 0xc45aef77, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&\
                                                h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&\
                                                h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&\
                                                h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&\
                                                h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&\
                                                h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 600, expect: 0x888AFA5B },
    crc32_test { crc: 0x0, buf: buf32k.0.as_ptr(), len: 32768, expect: 0x217726B2 },
    crc32_test { crc: 0x0, buf: buf32k.0.as_ptr(), len: 16384, expect: 0xE81722F0 },
];

unsafe fn hash(param: &crc32_test, crc32: crc32_func) {
    let mut crc: u32 = 0;
    if !param.buf.is_null() {
        if param.len != 0 {
            crc = crc32(param.crc as u32, param.buf, param.len as usize);
        } else {
            crc = param.crc as u32;
        }
    }
    assert_eq!(crc as c_ulong, param.expect);
}

/* Specifically to test where we had dodgy alignment in the ARMv8 CRC32
 * function. All others are either byte level access or use intrinsics
 * that work with unaligned access */
unsafe fn hash_align(param: i32, crc32: crc32_func) {
    let buf: *mut u8 = zng_alloc(size_of::<u8>() * (128 + param as usize)) as *mut u8;
    if !buf.is_null() {
        let _ = crc32(0, buf.add(param as usize), 128);
    } else {
        panic!();
    }
    zng_free(buf as *mut c_void);
}

/* Test large 1MB buffer with known CRC32 */
const buffer_size: usize = 1024 * 1024;

unsafe fn hash_large_buf(crc32: crc32_func) {
    let buffer = zng_alloc(buffer_size) as *mut u8;
    buffer.write_bytes(0x55, buffer_size);
    assert_eq!(crc32(0, buffer, buffer_size), 0x0026D5FB);
    zng_free(buffer as _);
}

macro_rules! TEST_CRC32 {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in tests {
                    hash(param, $func);
                }
            }
        }

        mod $name {
            use super::*;

            #[test]
            fn crc32_large_buf() {
                unsafe {
                    if $support_flag == 0 {
                        return;
                    }
                    hash_large_buf($func);
                }
            }
        }
    };
}

#[cfg(not(feature = "without_chorba"))]
TEST_CRC32!(generic_chorba, crc32_c, 1);
#[cfg(feature = "without_chorba")]
TEST_CRC32!(generic, crc32_c, 1);

TEST_CRC32!(braid, crc32_braid, 1);

#[cfg(feature = "disable_runtime_cpu_detection")]
TEST_CRC32!(native, z::arch_functions::native.crc32, 1);

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(any(feature = "arm_crc32", feature = "loongarch_crc"))]
const align_offsets: &[i32] = &[1, 2, 3, 4, 5, 6, 7];

macro_rules! TEST_CRC32_ALIGN {
    ($name:ident, $func:expr, $support_flag:expr) => {
        #[test]
        fn $name() {
            unsafe {
                if $support_flag == 0 {
                    return;
                }
                for param in align_offsets {
                    hash_align(*param, $func);
                }
            }
        }
    };
}

#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_crc32")]
TEST_CRC32!(armv8, crc32_armv8, test_cpu_features.arm.has_crc32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "arm_crc32")]
TEST_CRC32_ALIGN!(armv8_align, crc32_armv8, test_cpu_features.arm.has_crc32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "riscv_crc32_zbc")]
TEST_CRC32!(riscv, crc32_riscv64_zbc, test_cpu_features.riscv.has_zbc);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "power8_vsx_crc32")]
TEST_CRC32!(power8, crc32_power8, test_cpu_features.power.has_arch_2_07);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "s390_crc32_vx")]
TEST_CRC32!(vx, crc32_s390_vx, test_cpu_features.s390.has_vx);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_pclmulqdq_crc")]
TEST_CRC32!(pclmulqdq, crc32_pclmulqdq, test_cpu_features.x86.has_pclmulqdq);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "x86_vpclmulqdq_crc")]
TEST_CRC32!(vpclmulqdq, crc32_vpclmulqdq, (test_cpu_features.x86.has_pclmulqdq != 0 && test_cpu_features.x86.has_avx512_common != 0 && test_cpu_features.x86.has_vpclmulqdq != 0) as i32);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(not(feature = "without_chorba"), feature = "x86_sse2"))]
TEST_CRC32!(chorba_sse2, crc32_chorba_sse2, test_cpu_features.x86.has_sse2);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(all(not(feature = "without_chorba"), feature = "x86_sse41"))]
TEST_CRC32!(chorba_sse41, crc32_chorba_sse41, test_cpu_features.x86.has_sse41);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_crc")]
TEST_CRC32!(loongarch64, crc32_loongarch64, test_cpu_features.loongarch.has_crc);
#[cfg(not(feature = "disable_runtime_cpu_detection"))]
#[cfg(feature = "loongarch_crc")]
TEST_CRC32_ALIGN!(loongarch64_align, crc32_loongarch64, test_cpu_features.loongarch.has_crc);
