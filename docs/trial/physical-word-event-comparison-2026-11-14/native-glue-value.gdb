set pagination off
set debuginfod enabled off
set confirm off
break nodes.rs:1457
run -ini t.tex
printf "HIT\n"
info locals
p node
bt 4
