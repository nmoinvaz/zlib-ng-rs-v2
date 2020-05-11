# detect-sanitizer.cmake -- Detect supported compiler sanitizer flags
# Licensed under the Zlib license, see LICENSE.md for details

macro(add_memory_sanitizer_check)
    add_sanitizer("Memory" "-Z sanitizer=memory" STATUS)
endmacro()

macro(add_sanitizer_checks)
    add_sanitizer("Address" "-Z sanitizer=address" STATUS)
endmacro()
