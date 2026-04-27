import sys
import os
with open(os.getcwd() + "/" + sys.argv[1]) as f:
    data = f.readlines()

header = [data[0]];
data = data[1:];
data.reverse();
data = header + data

with open(os.getcwd() + "/" + sys.argv[1][:-4] + "_rev.csv", "w") as f:
    f.writelines(data)
