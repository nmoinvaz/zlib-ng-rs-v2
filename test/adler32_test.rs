/* adler32_test.rs -- unit test for adler32 in the zlib compression library
 * Copyright (C) 2020 IBM Corporation
 * Author: Rogerio Alves <rcardoso@linux.ibm.com>
 * For conditions of distribution and use, see copyright notice in zlib.rs
 */

use std::process::exit;
use std::ptr::null;
use z::zlib::adler32;

struct adler32_test {
    line: u32,
    adler: u32,
    buf: *const u8,
    len: u32,
    expect: u32,
}

unsafe fn test_adler32(adler: u32, buf: *const u8, len: u32, chk: u32, line: u32) {
    let res: u32 = adler32(adler, buf, len);
    if res != chk {
        eprintln!("FAIL [{}]: adler32 returned 0x{:08X} expected 0x{:08X}",
                  line, res, chk);
        exit(1);
    }
}

const tests: &[adler32_test] = &[
    adler32_test { line: line!(), adler: 0x1, buf: null(), len: 0, expect: 0x1 },
    adler32_test { line: line!(), adler: 0x1, buf: c"".as_ptr() as *const u8, len: 1, expect: 0x10001 },
    adler32_test { line: line!(), adler: 0x1, buf: c"a".as_ptr() as *const u8, len: 1, expect: 0x620062 },
    adler32_test { line: line!(), adler: 0x1, buf: c"abacus".as_ptr() as *const u8, len: 6, expect: 0x8400270 },
    adler32_test { line: line!(), adler: 0x1, buf: c"backlog".as_ptr() as *const u8, len: 7, expect: 0xb1f02d4 },
    adler32_test { line: line!(), adler: 0x1, buf: c"campfire".as_ptr() as *const u8, len: 8, expect: 0xea10348 },
    adler32_test { line: line!(), adler: 0x1, buf: c"delta".as_ptr() as *const u8, len: 5, expect: 0x61a020b },
    adler32_test { line: line!(), adler: 0x1, buf: c"executable".as_ptr() as *const u8, len: 10, expect: 0x16fa0423 },
    adler32_test { line: line!(), adler: 0x1, buf: c"file".as_ptr() as *const u8, len: 4, expect: 0x41401a1 },
    adler32_test { line: line!(), adler: 0x1, buf: c"greatest".as_ptr() as *const u8, len: 8, expect: 0xefa0360 },
    adler32_test { line: line!(), adler: 0x1, buf: c"inverter".as_ptr() as *const u8, len: 8, expect: 0xf6f0370 },
    adler32_test { line: line!(), adler: 0x1, buf: c"jigsaw".as_ptr() as *const u8, len: 6, expect: 0x8bd0286 },
    adler32_test { line: line!(), adler: 0x1, buf: c"karate".as_ptr() as *const u8, len: 6, expect: 0x8a50279 },
    adler32_test { line: line!(), adler: 0x1, buf: c"landscape".as_ptr() as *const u8, len: 9, expect: 0x126a03ac },
    adler32_test { line: line!(), adler: 0x1, buf: c"machine".as_ptr() as *const u8, len: 7, expect: 0xb5302d6 },
    adler32_test { line: line!(), adler: 0x1, buf: c"nanometer".as_ptr() as *const u8, len: 9, expect: 0x12d803ca },
    adler32_test { line: line!(), adler: 0x1, buf: c"oblivion".as_ptr() as *const u8, len: 8, expect: 0xf220363 },
    adler32_test { line: line!(), adler: 0x1, buf: c"panama".as_ptr() as *const u8, len: 6, expect: 0x8a1026f },
    adler32_test { line: line!(), adler: 0x1, buf: c"quest".as_ptr() as *const u8, len: 5, expect: 0x6970233 },
    adler32_test { line: line!(), adler: 0x1, buf: c"resource".as_ptr() as *const u8, len: 8, expect: 0xf8d0369 },
    adler32_test { line: line!(), adler: 0x1, buf: c"secret".as_ptr() as *const u8, len: 6, expect: 0x8d10287 },
    adler32_test { line: line!(), adler: 0x1, buf: c"ultimate".as_ptr() as *const u8, len: 8, expect: 0xf8d0366 },
    adler32_test { line: line!(), adler: 0x1, buf: c"vector".as_ptr() as *const u8, len: 6, expect: 0x8fb0294 },
    adler32_test { line: line!(), adler: 0x1, buf: c"walrus".as_ptr() as *const u8, len: 6, expect: 0x918029f },
    adler32_test { line: line!(), adler: 0x1, buf: c"xeno".as_ptr() as *const u8, len: 4, expect: 0x45e01bb },
    adler32_test { line: line!(), adler: 0x1, buf: c"yelling".as_ptr() as *const u8, len: 7, expect: 0xbfe02f5 },
    adler32_test { line: line!(), adler: 0x1, buf: c"zero".as_ptr() as *const u8, len: 4, expect: 0x46e01c1 },
    adler32_test { line: line!(), adler: 0x1, buf: c"4BJD7PocN1VqX0jXVpWB".as_ptr() as *const u8, len: 20, expect: 0x3eef064d },
    adler32_test { line: line!(), adler: 0x1, buf: c"F1rPWI7XvDs6nAIRx41l".as_ptr() as *const u8, len: 20, expect: 0x425d065f },
    adler32_test { line: line!(), adler: 0x1, buf: c"ldhKlsVkPFOveXgkGtC2".as_ptr() as *const u8, len: 20, expect: 0x4f1a073e },
    adler32_test { line: line!(), adler: 0x1, buf: c"5KKnGOOrs8BvJ35iKTOS".as_ptr() as *const u8, len: 20, expect: 0x42290650 },
    adler32_test { line: line!(), adler: 0x1, buf: c"0l1tw7GOcem06Ddu7yn4".as_ptr() as *const u8, len: 20, expect: 0x43fd0690 },
    adler32_test { line: line!(), adler: 0x1, buf: c"MCr47CjPIn9R1IvE1Tm5".as_ptr() as *const u8, len: 20, expect: 0x3f770609 },
    adler32_test { line: line!(), adler: 0x1, buf: c"UcixbzPKTIv0SvILHVdO".as_ptr() as *const u8, len: 20, expect: 0x4c7c0703 },
    adler32_test { line: line!(), adler: 0x1, buf: c"dGnAyAhRQDsWw0ESou24".as_ptr() as *const u8, len: 20, expect: 0x48ac06b7 },
    adler32_test { line: line!(), adler: 0x1, buf: c"di0nvmY9UYMYDh0r45XT".as_ptr() as *const u8, len: 20, expect: 0x489a0698 },
    adler32_test { line: line!(), adler: 0x1, buf: c"2XKDwHfAhFsV0RhbqtvH".as_ptr() as *const u8, len: 20, expect: 0x44a906e6 },
    adler32_test { line: line!(), adler: 0x1, buf: c"ZhrANFIiIvRnqClIVyeD".as_ptr() as *const u8, len: 20, expect: 0x4a29071c },
    adler32_test { line: line!(), adler: 0x1, buf: c"v7Q9ehzioTOVeDIZioT1".as_ptr() as *const u8, len: 20, expect: 0x4a7706f9 },
    adler32_test { line: line!(), adler: 0x1, buf: c"Yod5hEeKcYqyhfXbhxj2".as_ptr() as *const u8, len: 20, expect: 0x4ce60769 },
    adler32_test { line: line!(), adler: 0x1, buf: c"GehSWY2ay4uUKhehXYb0".as_ptr() as *const u8, len: 20, expect: 0x48ae06e5 },
    adler32_test { line: line!(), adler: 0x1, buf: c"kwytJmq6UqpflV8Y8GoE".as_ptr() as *const u8, len: 20, expect: 0x51d60750 },
    adler32_test { line: line!(), adler: 0x1, buf: c"70684206568419061514".as_ptr() as *const u8, len: 20, expect: 0x2b100414 },
    adler32_test { line: line!(), adler: 0x1, buf: c"42015093765128581010".as_ptr() as *const u8, len: 20, expect: 0x2a550405 },
    adler32_test { line: line!(), adler: 0x1, buf: c"88214814356148806939".as_ptr() as *const u8, len: 20, expect: 0x2b450423 },
    adler32_test { line: line!(), adler: 0x1, buf: c"43472694284527343838".as_ptr() as *const u8, len: 20, expect: 0x2b460421 },
    adler32_test { line: line!(), adler: 0x1, buf: c"49769333513942933689".as_ptr() as *const u8, len: 20, expect: 0x2bc1042b },
    adler32_test { line: line!(), adler: 0x1, buf: c"54979784887993251199".as_ptr() as *const u8, len: 20, expect: 0x2ccd043d },
    adler32_test { line: line!(), adler: 0x1, buf: c"58360544869206793220".as_ptr() as *const u8, len: 20, expect: 0x2b68041a },
    adler32_test { line: line!(), adler: 0x1, buf: c"27347953487840714234".as_ptr() as *const u8, len: 20, expect: 0x2b84041d },
    adler32_test { line: line!(), adler: 0x1, buf: c"07650690295365319082".as_ptr() as *const u8, len: 20, expect: 0x2afa0417 },
    adler32_test { line: line!(), adler: 0x1, buf: c"42655507906821911703".as_ptr() as *const u8, len: 20, expect: 0x2aff0412 },
    adler32_test { line: line!(), adler: 0x1, buf: c"29977409200786225655".as_ptr() as *const u8, len: 20, expect: 0x2b8d0420 },
    adler32_test { line: line!(), adler: 0x1, buf: c"85181542907229116674".as_ptr() as *const u8, len: 20, expect: 0x2b140419 },
    adler32_test { line: line!(), adler: 0x1, buf: c"87963594337989416799".as_ptr() as *const u8, len: 20, expect: 0x2c8e043f },
    adler32_test { line: line!(), adler: 0x1, buf: c"21395988329504168551".as_ptr() as *const u8, len: 20, expect: 0x2b68041f },
    adler32_test { line: line!(), adler: 0x1, buf: c"51991013580943379423".as_ptr() as *const u8, len: 20, expect: 0x2af10417 },
    adler32_test { line: line!(), adler: 0x1, buf: c"*]+@!);({_$;}[_},?{?;(_?,=-][@".as_ptr() as *const u8, len: 30, expect: 0x7c9d0841 },
    adler32_test { line: line!(), adler: 0x1, buf: c"_@:_).&(#.[:[{[:)$++-($_;@[)}+".as_ptr() as *const u8, len: 30, expect: 0x71060751 },
    adler32_test { line: line!(), adler: 0x1, buf: c"&[!,[$_==}+.]@!;*(+},[;:)$;)-@".as_ptr() as *const u8, len: 30, expect: 0x7095070a },
    adler32_test { line: line!(), adler: 0x1, buf: c"]{.[.+?+[[=;[?}_#&;[=)__$$:+=_".as_ptr() as *const u8, len: 30, expect: 0x82530815 },
    adler32_test { line: line!(), adler: 0x1, buf: c"-%.)=/[@].:.(:,()$;=%@-$?]{%+%".as_ptr() as *const u8, len: 30, expect: 0x61250661 },
    adler32_test { line: line!(), adler: 0x1, buf: c"+]#$(@&.=:,*];/.!]%/{:){:@(;)$".as_ptr() as *const u8, len: 30, expect: 0x642006a3 },
    adler32_test { line: line!(), adler: 0x1, buf: c")-._.:?[&:.=+}(*$/=!.${;(=$@!}".as_ptr() as *const u8, len: 30, expect: 0x674206cb },
    adler32_test { line: line!(), adler: 0x1, buf: c":(_*&%/[[}+,?#$&*+#[([*-/#;%(]".as_ptr() as *const u8, len: 30, expect: 0x67670680 },
    adler32_test { line: line!(), adler: 0x1, buf: c"{[#-;:$/{)(+[}#]/{&!%(@)%:@-$:".as_ptr() as *const u8, len: 30, expect: 0x7547070f },
    adler32_test { line: line!(), adler: 0x1, buf: c"_{$*,}(&,@.)):=!/%(&(,,-?$}}}!".as_ptr() as *const u8, len: 30, expect: 0x69ea06ee },
    adler32_test { line: line!(), adler: 0x1, buf: c"e$98KNzqaV)Y:2X?]77].{gKRD4G5{mHZk,Z)SpU%L3FSgv!Wb8MLAFdi{+fp)c,@8m6v)yXg@]HBDFk?.4&}g5_udE*JHCiH=aL".as_ptr() as *const u8, len: 100, expect: 0x1b01e92 },
    adler32_test { line: line!(), adler: 0x1, buf: c"r*Fd}ef+5RJQ;+W=4jTR9)R*p!B;]Ed7tkrLi;88U7g@3v!5pk2X6D)vt,.@N8c]@yyEcKi[vwUu@.Ppm@C6%Mv*3Nw}Y,58_aH)".as_ptr() as *const u8, len: 100, expect: 0xfbdb1e96 },
    adler32_test { line: line!(), adler: 0x1, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 100, expect: 0x47a61ec8 },
    adler32_test { line: line!(), adler: 0x1, buf: c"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\
     byRKqAu3J".as_ptr() as *const u8, len: 5552, expect: 0x8b81718f },
    adler32_test { line: line!(), adler: 0x7a30360d, buf: null(), len: 0, expect: 0x1 },
    adler32_test { line: line!(), adler: 0x6fd767ee, buf: c"".as_ptr() as *const u8, len: 1, expect: 0xd7c567ee },
    adler32_test { line: line!(), adler: 0xefeb7589, buf: c"a".as_ptr() as *const u8, len: 1, expect: 0x65e475ea },
    adler32_test { line: line!(), adler: 0x61cf7e6b, buf: c"abacus".as_ptr() as *const u8, len: 6, expect: 0x60b880da },
    adler32_test { line: line!(), adler: 0xdc712e2, buf: c"backlog".as_ptr() as *const u8, len: 7, expect: 0x9d0d15b5 },
    adler32_test { line: line!(), adler: 0xad23c7fd, buf: c"campfire".as_ptr() as *const u8, len: 8, expect: 0xfbfecb44 },
    adler32_test { line: line!(), adler: 0x85cb2317, buf: c"delta".as_ptr() as *const u8, len: 5, expect: 0x3b622521 },
    adler32_test { line: line!(), adler: 0x9eed31b0, buf: c"executable".as_ptr() as *const u8, len: 10, expect: 0xa6db35d2 },
    adler32_test { line: line!(), adler: 0xb94f34ca, buf: c"file".as_ptr() as *const u8, len: 4, expect: 0x9096366a },
    adler32_test { line: line!(), adler: 0xab058a2, buf: c"greatest".as_ptr() as *const u8, len: 8, expect: 0xded05c01 },
    adler32_test { line: line!(), adler: 0x5bff2b7a, buf: c"inverter".as_ptr() as *const u8, len: 8, expect: 0xc7452ee9 },
    adler32_test { line: line!(), adler: 0x605c9a5f, buf: c"jigsaw".as_ptr() as *const u8, len: 6, expect: 0x7899ce4 },
    adler32_test { line: line!(), adler: 0x51bdeea5, buf: c"karate".as_ptr() as *const u8, len: 6, expect: 0xf285f11d },
    adler32_test { line: line!(), adler: 0x85c21c79, buf: c"landscape".as_ptr() as *const u8, len: 9, expect: 0x98732024 },
    adler32_test { line: line!(), adler: 0x97216f56, buf: c"machine".as_ptr() as *const u8, len: 7, expect: 0xadf4722b },
    adler32_test { line: line!(), adler: 0x18444af2, buf: c"nanometer".as_ptr() as *const u8, len: 9, expect: 0xcdb34ebb },
    adler32_test { line: line!(), adler: 0xbe6ce359, buf: c"oblivion".as_ptr() as *const u8, len: 8, expect: 0xe8b7e6bb },
    adler32_test { line: line!(), adler: 0x843071f1, buf: c"panama".as_ptr() as *const u8, len: 6, expect: 0x389e745f },
    adler32_test { line: line!(), adler: 0xf2480c60, buf: c"quest".as_ptr() as *const u8, len: 5, expect: 0x36c90e92 },
    adler32_test { line: line!(), adler: 0x2d2feb3d, buf: c"resource".as_ptr() as *const u8, len: 8, expect: 0x9705eea5 },
    adler32_test { line: line!(), adler: 0x7490310a, buf: c"secret".as_ptr() as *const u8, len: 6, expect: 0xa3a63390 },
    adler32_test { line: line!(), adler: 0x97d247d4, buf: c"ultimate".as_ptr() as *const u8, len: 8, expect: 0xe6154b39 },
    adler32_test { line: line!(), adler: 0x93cf7599, buf: c"vector".as_ptr() as *const u8, len: 6, expect: 0x5e87782c },
    adler32_test { line: line!(), adler: 0x73c84278, buf: c"walrus".as_ptr() as *const u8, len: 6, expect: 0xbc84516 },
    adler32_test { line: line!(), adler: 0x228a87d1, buf: c"xeno".as_ptr() as *const u8, len: 4, expect: 0x4646898b },
    adler32_test { line: line!(), adler: 0xa7a048d0, buf: c"yelling".as_ptr() as *const u8, len: 7, expect: 0xb1654bc4 },
    adler32_test { line: line!(), adler: 0x1f0ded40, buf: c"zero".as_ptr() as *const u8, len: 4, expect: 0xd8a4ef00 },
    adler32_test { line: line!(), adler: 0xa804a62f, buf: c"4BJD7PocN1VqX0jXVpWB".as_ptr() as *const u8, len: 20, expect: 0xe34eac7b },
    adler32_test { line: line!(), adler: 0x508fae6a, buf: c"F1rPWI7XvDs6nAIRx41l".as_ptr() as *const u8, len: 20, expect: 0x33f2b4c8 },
    adler32_test { line: line!(), adler: 0xe5adaf4f, buf: c"ldhKlsVkPFOveXgkGtC2".as_ptr() as *const u8, len: 20, expect: 0xe7b1b68c },
    adler32_test { line: line!(), adler: 0x67136a40, buf: c"5KKnGOOrs8BvJ35iKTOS".as_ptr() as *const u8, len: 20, expect: 0xf6a0708f },
    adler32_test { line: line!(), adler: 0xb00c4a10, buf: c"0l1tw7GOcem06Ddu7yn4".as_ptr() as *const u8, len: 20, expect: 0xbd8f509f },
    adler32_test { line: line!(), adler: 0x2e0c84b5, buf: c"MCr47CjPIn9R1IvE1Tm5".as_ptr() as *const u8, len: 20, expect: 0xcc298abd },
    adler32_test { line: line!(), adler: 0x81238d44, buf: c"UcixbzPKTIv0SvILHVdO".as_ptr() as *const u8, len: 20, expect: 0xd7809446 },
    adler32_test { line: line!(), adler: 0xf853aa92, buf: c"dGnAyAhRQDsWw0ESou24".as_ptr() as *const u8, len: 20, expect: 0x9525b148 },
    adler32_test { line: line!(), adler: 0x5a692325, buf: c"di0nvmY9UYMYDh0r45XT".as_ptr() as *const u8, len: 20, expect: 0x620029bc },
    adler32_test { line: line!(), adler: 0x3275b9f, buf: c"2XKDwHfAhFsV0RhbqtvH".as_ptr() as *const u8, len: 20, expect: 0x70916284 },
    adler32_test { line: line!(), adler: 0x38371feb, buf: c"ZhrANFIiIvRnqClIVyeD".as_ptr() as *const u8, len: 20, expect: 0xd52706 },
    adler32_test { line: line!(), adler: 0xafc8bf62, buf: c"v7Q9ehzioTOVeDIZioT1".as_ptr() as *const u8, len: 20, expect: 0xeeb4c65a },
    adler32_test { line: line!(), adler: 0x9b07db73, buf: c"Yod5hEeKcYqyhfXbhxj2".as_ptr() as *const u8, len: 20, expect: 0xde3e2db },
    adler32_test { line: line!(), adler: 0xe75b214, buf: c"GehSWY2ay4uUKhehXYb0".as_ptr() as *const u8, len: 20, expect: 0x4171b8f8 },
    adler32_test { line: line!(), adler: 0x72d0fe6f, buf: c"kwytJmq6UqpflV8Y8GoE".as_ptr() as *const u8, len: 20, expect: 0xa66a05cd },
    adler32_test { line: line!(), adler: 0xf857a4b1, buf: c"70684206568419061514".as_ptr() as *const u8, len: 20, expect: 0x1f9a8c4 },
    adler32_test { line: line!(), adler: 0x54b8e14, buf: c"42015093765128581010".as_ptr() as *const u8, len: 20, expect: 0x49c19218 },
    adler32_test { line: line!(), adler: 0xd6aa5616, buf: c"88214814356148806939".as_ptr() as *const u8, len: 20, expect: 0xbbfc5a38 },
    adler32_test { line: line!(), adler: 0x11e63098, buf: c"43472694284527343838".as_ptr() as *const u8, len: 20, expect: 0x93434b8 },
    adler32_test { line: line!(), adler: 0xbe92385, buf: c"49769333513942933689".as_ptr() as *const u8, len: 20, expect: 0xfe1827af },
    adler32_test { line: line!(), adler: 0x49511de0, buf: c"54979784887993251199".as_ptr() as *const u8, len: 20, expect: 0xcba8221c },
    adler32_test { line: line!(), adler: 0x3db13bc1, buf: c"58360544869206793220".as_ptr() as *const u8, len: 20, expect: 0x14643fda },
    adler32_test { line: line!(), adler: 0xbb899bea, buf: c"27347953487840714234".as_ptr() as *const u8, len: 20, expect: 0x1604a006 },
    adler32_test { line: line!(), adler: 0xf6cd9436, buf: c"07650690295365319082".as_ptr() as *const u8, len: 20, expect: 0xb69f984c },
    adler32_test { line: line!(), adler: 0x9109e6c3, buf: c"42655507906821911703".as_ptr() as *const u8, len: 20, expect: 0xc43eead4 },
    adler32_test { line: line!(), adler: 0x75770fc, buf: c"29977409200786225655".as_ptr() as *const u8, len: 20, expect: 0x707751b },
    adler32_test { line: line!(), adler: 0x69b1d19b, buf: c"85181542907229116674".as_ptr() as *const u8, len: 20, expect: 0xf5bdd5b3 },
    adler32_test { line: line!(), adler: 0xc6132975, buf: c"87963594337989416799".as_ptr() as *const u8, len: 20, expect: 0x2fed2db3 },
    adler32_test { line: line!(), adler: 0xd58cb00c, buf: c"21395988329504168551".as_ptr() as *const u8, len: 20, expect: 0xc2a2b42a },
    adler32_test { line: line!(), adler: 0xb63b8caa, buf: c"51991013580943379423".as_ptr() as *const u8, len: 20, expect: 0xdf0590c0 },
    adler32_test { line: line!(), adler: 0x8a45a2b8, buf: c"*]+@!);({_$;}[_},?{?;(_?,=-][@".as_ptr() as *const u8, len: 30, expect: 0x1980aaf8 },
    adler32_test { line: line!(), adler: 0xcbe95b78, buf: c"_@:_).&(#.[:[{[:)$++-($_;@[)}+".as_ptr() as *const u8, len: 30, expect: 0xf58662c8 },
    adler32_test { line: line!(), adler: 0x4ef8a54b, buf: c"&[!,[$_==}+.]@!;*(+},[;:)$;)-@".as_ptr() as *const u8, len: 30, expect: 0x1f65ac54 },
    adler32_test { line: line!(), adler: 0x76ad267a, buf: c"]{.[.+?+[[=;[?}_#&;[=)__$$:+=_".as_ptr() as *const u8, len: 30, expect: 0x7b792e8e },
    adler32_test { line: line!(), adler: 0x569e613c, buf: c"-%.)=/[@].:.(:,()$;=%@-$?]{%+%".as_ptr() as *const u8, len: 30, expect: 0x1d61679c },
    adler32_test { line: line!(), adler: 0x36aa61da, buf: c"+]#$(@&.=:,*];/.!]%/{:){:@(;)$".as_ptr() as *const u8, len: 30, expect: 0x12ec687c },
    adler32_test { line: line!(), adler: 0xf67222df, buf: c")-._.:?[&:.=+}(*$/=!.${;(=$@!}".as_ptr() as *const u8, len: 30, expect: 0x740329a9 },
    adler32_test { line: line!(), adler: 0x74b34fd3, buf: c":(_*&%/[[}+,?#$&*+#[([*-/#;%(]".as_ptr() as *const u8, len: 30, expect: 0x374c5652 },
    adler32_test { line: line!(), adler: 0x351fd770, buf: c"{[#-;:$/{)(+[}#]/{&!%(@)%:@-$:".as_ptr() as *const u8, len: 30, expect: 0xeadfde7e },
    adler32_test { line: line!(), adler: 0xc45aef77, buf: c"_{$*,}(&,@.)):=!/%(&(,,-?$}}}!".as_ptr() as *const u8, len: 30, expect: 0x3fcbf664 },
    adler32_test { line: line!(), adler: 0xd034ea71, buf: c"e$98KNzqaV)Y:2X?]77].{gKRD4G5{mHZk,Z)SpU%L3FSgv!Wb8MLAFdi{+fp)c,@8m6v)yXg@]HBDFk?.4&}g5_udE*JHCiH=aL".as_ptr() as *const u8, len: 100, expect: 0x6b080911 },
    adler32_test { line: line!(), adler: 0xdeadc0de, buf: c"r*Fd}ef+5RJQ;+W=4jTR9)R*p!B;]Ed7tkrLi;88U7g@3v!5pk2X6D)vt,.@N8c]@yyEcKi[vwUu@.Ppm@C6%Mv*3Nw}Y,58_aH)".as_ptr() as *const u8, len: 100, expect: 0x355fdf73 },
    adler32_test { line: line!(), adler: 0xba5eba11, buf: c"h{bcmdC+a;t+Cf{6Y_dFq-{X4Yu&7uNfVDh?q&_u.UWJU],-GiH7ADzb7-V.Q%4=+v!$L9W+T=bP]$_:]Vyg}A.ygD.r;h-D]m%&".as_ptr() as *const u8, len: 100, expect: 0xb48bd8d8 },
    adler32_test { line: line!(), adler: 0x7712aa45, buf: c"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\
     byRKqAu3J".as_ptr() as *const u8, len: 5552, expect: 0x7dc51be2 },
];

const test_size: usize = tests.len();

fn main() {
    let mut i = 0;
    while i < test_size {
        unsafe {
            test_adler32(tests[i].adler, tests[i].buf, tests[i].len, tests[i].expect, tests[i].line);
        }
        i += 1;
    }
}
