# crate-root.cmake -- Copy lib.rs with full paths to its modules
file(READ ${DIR}/lib.rs text)
string(REGEX REPLACE "path = \"([^\"]+)\"" "path = \"${DIR}/\\1\"" text "${text}")
# The space marks the modules that have a path already.
string(REGEX REPLACE "(path = \"[^\"]+\"\\)?\\]\n(#[^\n]*\n)*[^\n]*mod [a-z0-9_#]+);" "\\1 ;" text "${text}")
string(REGEX REPLACE "\n([^\n]*mod (r#)?([a-z0-9_]+));" "\n#[path = \"${DIR}/\\3.rs\"]\n\\1 ;" text "${text}")
file(WRITE ${OUTPUT} "${text}")
