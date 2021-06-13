# detect-sanitizer.cmake -- Detect supported compiler sanitizer flags
# Licensed under the Zlib license, see LICENSE.md for details

macro(add_address_sanitizer)
    add_sanitizer("Address" "-Z sanitizer=address" STATUS)
endmacro()

macro(add_memory_sanitizer)
    add_sanitizer("Memory" "-Z sanitizer=memory" STATUS)
endmacro()

macro(add_thread_sanitizer)
    add_sanitizer("Thread" "-Z sanitizer=thread" STATUS)
endmacro()

macro(add_undefined_sanitizer)
    add_sanitizer("Undefined behavior" "-C overflow-checks=on -C debug-assertions=on" STATUS)
endmacro()
