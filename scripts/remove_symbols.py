import sys
import os

with open(os.getcwd() + "/" + sys.argv[1]) as f:
    data = f.readlines()

clean_data = [data[0]]
for row in data[1:]:
    row = row.split(",")
    row[1] = row[1][1:]
    row[3] = row[3][1:]
    row[4] = row[4][1:]
    row[5] = row[5][1:]
    row = ",".join(row)

    clean_data.append(row)

with open(os.getcwd() + "/" + sys.argv[1][:-4] + "_clean.csv", "w") as f:
    f.writelines(clean_data)
