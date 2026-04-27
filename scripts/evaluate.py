import pandas as pd
import numpy as np
from datetime import datetime
import plotly.graph_objects as go
import plotly.express as px

# --------------
# ANALYZE EQUITY
# --------------

balances_data = pd.read_csv("backtests/latest/balances.csv", delimiter=',')
# Normalize equity
balances_data["norm equity"] = balances_data["equity"] / balances_data["equity"][0]

# Calculate drawdown
cumulative_max = balances_data["norm equity"].cummax()
drawdown = (balances_data["norm equity"] - cumulative_max) / cumulative_max
max_drawdown = min(drawdown)

total_returns = balances_data["norm equity"].iloc[-1]
returns_std = balances_data["norm equity"].std()
sharpe_ratio = total_returns / returns_std

# ------------------------
# ANALYZE CLOSED POSITIONS
# ------------------------

closed_positions = pd.read_csv("backtests/latest/closed_positions.csv", delimiter=',')
closed_position_count = len(closed_positions)
win_rate = closed_positions["pnl_prc"].gt(0).sum() / closed_position_count
sl_hit_rate = closed_positions["close_message"].eq("stop-loss hit").sum() / closed_position_count;
tp_hit_rate = closed_positions["close_message"].eq("take-profit hit").sum() / closed_position_count;

entry = pd.to_datetime(closed_positions["entry"], format="%Y_%m_%d-%H_%M_%S")
exit = pd.to_datetime(closed_positions["exit"], format="%Y_%m_%d-%H_%M_%S")
hold = (exit - entry).dt.days
hold_mean = hold.mean()

print(f"Total Returns: {round(total_returns * 100, 4):.4f}%")
print(f"Number Of Closed Positions: {closed_position_count}")
print(f"Trade win-rate: {round(win_rate * 100, 4):.4f}%")
print(f"Closed Due To SL: {round(sl_hit_rate * 100, 4):.4f}%")
print(f"Closed Due To TP: {round(tp_hit_rate * 100, 4):.4f}%")
print(f"Trade Hold Mean: {round(hold_mean, 4):.4f}")
print(f"Max Drawdown: {round(max_drawdown * 100, 4):.4f}%")
print(f"Sharpe Ratio: {round(sharpe_ratio, 4):.4f}")


# ----
# PLOT
# ----

# Plot trades
date_time = pd.read_csv("backtests/latest/date_times.csv", delimiter=',')
date_time = pd.to_datetime(date_time["date_time"], format="%Y_%m_%d-%H_%M_%S")

symbols = pd.read_csv("backtests/latest/symbols.csv")
for symbol in symbols["symbols"]:
    # Plot price
    data = pd.read_csv(f"backtests/latest/{symbol}.csv", delimiter=',')
    data["date_time"] = date_time
    data.set_index("date_time", inplace=True)
    
    fig = go.Figure(data=[go.Candlestick(x=date_time,
        open=data['open'],
        high=data['high'],
        low=data['low'],
        close=data['close'])],
        layout={"title": symbol.upper()})

    # Plot closed positions
    symbol_closed_positions = closed_positions[closed_positions["ticker"] == symbol];

    offset = 4

    # Entry markers
    x1 = pd.to_datetime(pd.Series(symbol_closed_positions["entry"]), format="%Y_%m_%d-%H_%M_%S")
    y1 = data.loc[x1]["close"];
    fig.add_scatter(
        mode="markers",
        x=x1,
        y=[val - offset if qty >= 0 else val + offset for val, qty in zip(y1, symbol_closed_positions["quantity"])],
        marker_symbol=["star-triangle-up" if qty >= 0 else "star-triangle-down" for qty in symbol_closed_positions["quantity"]],
        marker_color=["green" if qty >= 0 else "red" for qty in symbol_closed_positions["quantity"]],
        marker_size=15)

    # Exit markers
    x2 = pd.to_datetime(pd.Series(symbol_closed_positions["exit"]), format="%Y_%m_%d-%H_%M_%S")
    y2 = data.loc[x2]["close"];
    fig.add_scatter(
        mode="markers",
        x=x2,
        y=[val + offset if qty >= 0 else val - offset for val, qty in zip(y2, symbol_closed_positions["quantity"])],
        marker_symbol=["star-triangle-down" if qty >= 0 else "star-triangle-up" for qty in symbol_closed_positions["quantity"]],
        marker_color=["red" if qty >= 0 else "green" for qty in symbol_closed_positions["quantity"]],
        marker_size=15)


# Plot equity
fig = px.line(x=date_time, y=balances_data["norm equity"], title="equity")

fig.show()
