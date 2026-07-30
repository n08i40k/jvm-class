#!/bin/sh
set -eu

cd "$(dirname "$0")"

rm -rf classes
mkdir classes

javac \
    --release 8 \
    -Xlint:-options \
    -g \
    -parameters \
    -encoding UTF-8 \
    -d classes \
    $(find java -name '*.java')

find classes -name '*.class' | sort
