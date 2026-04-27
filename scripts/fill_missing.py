# import numpy as np
import pandas as pd
import os
import sys

# https://stackoverflow.com/questions/46869581/how-to-add-automatically-data-to-the-missing-days-in-historical-stock-prices
    
path = os.getcwd() + "/" + sys.argv[1]
df = pd.read_csv(path)

cols = df.columns # store column order
df.Date = pd.to_datetime(df["Date"],format="%m/%d/%Y") # convert col Date to datetime
df.set_index("Date",inplace=True) # set col Date as index
df = df.resample("D").ffill().reset_index() # resample Days and fill values

df = df[cols] # revert order
df.sort_values(by="Date",ascending=True,inplace=True) # sort by date
df["Date"] = df["Date"].dt.strftime("%d-%b-%y") # revert date format
df.to_csv(path[:-4] + "_new.csv", index=False, header=True) #specify outputfile if needed
