cargo build
for SOURCE in ./samples/*.mila; do
    SOURCE_NAME=$(echo "$SOURCE" | cut -d '/' -f 3 | cut -d '.' -f 1)

    echo "== Compiling $SOURCE =="
    rm -f "a.ir"
    "./target/debug/mila" compile --input "$SOURCE" > "a.ir" 2>/dev/null
    rm -f "a.s"
    llc "a.ir" -o "a.s" -relocation-model=pic &&
    clang "a.s" "./src/fce.c" -o "a.out"

    for OUT_FILE in ./tests/"$SOURCE_NAME".*.out; do
        if ! [ -f "$OUT_FILE" ]; then
            continue;
        fi

        FILE_NAME=$(echo "$OUT_FILE" | cut -d '/' -f 3 | cut -d '.' -f 1,2)

        IN_FILE="./tests/$FILE_NAME.in"
        echo "= Run: $IN_FILE ="

        if [ -f "$IN_FILE" ]; then
             echo "Input: $IN_FILE"
             OUTPUT=$(./a.out < "$IN_FILE" 2>/dev/null)
        else
             echo "Input: ----"
             OUTPUT=$(./a.out 2>/dev/null)
        fi

        RESULT="$(diff <(cat "$OUT_FILE") <(echo "$OUTPUT"))"
        if [ "$RESULT" != "" ]; then
            echo "== Difference for $FILE_NAME =="
            echo "$RESULT"
        fi
    done
done
