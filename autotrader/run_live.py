from lightstreamer.client import *

class SubListener:
  def onItemUpdate(self, update):
    print(update.getValue("CONFIRMS"))

loggerProvider = ConsoleLoggerProvider(ConsoleLogLevel.WARN)
LightstreamerClient.setLoggerProvider(loggerProvider)

ls_client = LightstreamerClient("https://demo-apd.marketdatasystems.com", None)
ls_client.connectionDetails.setUser("rubengrimapi")
ls_client.connectionDetails.setPassword("CST-24c5b0ee70a7d79aafc3add82cb99cb39638a092906b9f6a52803f4d86f9ecCC01113|XST-2ebe88ea3738aba6e78e4eb976b4c972128131e27add946c89f8e6a9f4c49eCD01113")
ls_client.connect()

subscription = Subscription(
    mode="DISTINCT",
    items=["TRADE:Z5QKYE"],
    fields=["CONFIRMS"])
subscription.addListener(SubListener())
ls_client.subscribe(subscription)

input()

ls_client.unsubscribe(subscription)
ls_client.disconnect()

